use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write as _};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use tokio::sync::mpsc;
use uuid::Uuid;

use crate::Typed;

const LOCK: &str = "purrdr.lock";
const PORT: &str = "purrdr.port";
const HEARD: &[u8] = b"ok";
const TRIES: usize = 5;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);
const LONGEST_LINK: usize = 16 * 1024;
const PATIENCE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlreadyOpen {
    BroughtForward,
    LeftAlone,
    NotAnswering,
}

#[derive(Debug)]
pub struct OnlyOne {
    _lock: Option<File>,
    opened_again: Option<OpenedAgain>,
}

impl OnlyOne {
    pub fn claim(folder: &Path) -> Result<Self, AlreadyOpen> {
        Self::claim_with(folder, None)
    }

    pub fn claim_with(folder: &Path, link: Option<&Typed>) -> Result<Self, AlreadyOpen> {
        Self::claim_quietly(folder).map_err(|_| bring_forward(folder, link))
    }

    pub fn claim_quietly(folder: &Path) -> Result<Self, AlreadyOpen> {
        let lock = match take_lock(folder) {
            Ok(lock) => lock,
            Err(TryLockError::WouldBlock) => return Err(AlreadyOpen::LeftAlone),
            Err(TryLockError::Error(_)) => {
                return Ok(Self {
                    _lock: None,
                    opened_again: None,
                });
            }
        };
        Ok(Self {
            _lock: Some(lock),
            opened_again: listen(folder).ok(),
        })
    }

    pub fn take_opened_again(&mut self) -> Option<OpenedAgain> {
        self.opened_again.take()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskedTo {
    ComeForward,
    Open(Typed),
}

#[derive(Debug)]
pub struct OpenedAgain(mpsc::UnboundedReceiver<AskedTo>);

impl OpenedAgain {
    pub async fn next(&mut self) -> Option<AskedTo> {
        self.0.recv().await
    }
}

fn take_lock(folder: &Path) -> Result<File, TryLockError> {
    let open = || {
        fs::create_dir_all(folder)?;
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(LOCK))
    };
    let lock = open().map_err(TryLockError::Error)?;
    lock.try_lock()?;
    Ok(lock)
}

fn listen(folder: &Path) -> io::Result<OpenedAgain> {
    let file = folder.join(PORT);
    fs::remove_file(&file).ok();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let secret = Uuid::new_v4().to_string();
    let port = listener.local_addr()?.port();
    write_privately(&file, &format!("{port} {secret}"))?;
    let (heard, opened_again) = mpsc::unbounded_channel();
    thread::Builder::new()
        .name("purrdr-opened-again".into())
        .spawn(move || {
            for visitor in listener.incoming() {
                let asked = visitor.and_then(|visitor| answer(visitor, &secret));
                if let Ok(Some(asked)) = asked
                    && heard.send(asked).is_err()
                {
                    return;
                }
            }
        })?;
    Ok(OpenedAgain(opened_again))
}

fn write_privately(file: &PathBuf, text: &str) -> io::Result<()> {
    let unfinished = file.with_extension("new");
    fs::remove_file(&unfinished).ok();
    let mut options = File::options();
    options.create_new(true).write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(&unfinished)?.write_all(text.as_bytes())?;
    fs::rename(unfinished, file)
}

fn answer(mut visitor: TcpStream, secret: &str) -> io::Result<Option<AskedTo>> {
    visitor.set_read_timeout(Some(PATIENCE))?;
    visitor.set_write_timeout(Some(PATIENCE))?;
    let mut said = vec![0; secret.len()];
    visitor.read_exact(&mut said)?;
    if said != secret.as_bytes() {
        return Ok(None);
    }
    visitor.write_all(HEARD)?;
    let mut link = Vec::new();
    let read = visitor.take(LONGEST_LINK as u64).read_to_end(&mut link);
    let link = read.ok().and_then(|_| String::from_utf8(link).ok());
    Ok(Some(match link.filter(|link| !link.is_empty()) {
        Some(link) => AskedTo::Open(Typed::new(link)),
        None => AskedTo::ComeForward,
    }))
}

fn bring_forward(folder: &Path, link: Option<&Typed>) -> AlreadyOpen {
    for attempt in 0..TRIES {
        if attempt > 0 {
            thread::sleep(BETWEEN_TRIES);
        }
        if knock(&folder.join(PORT), link).is_ok() {
            return AlreadyOpen::BroughtForward;
        }
    }
    AlreadyOpen::NotAnswering
}

fn knock(file: &Path, link: Option<&Typed>) -> io::Result<()> {
    let written = fs::read_to_string(file)?;
    let unknown = || io::Error::from(io::ErrorKind::InvalidData);
    let (port, secret) = written.split_once(' ').ok_or_else(unknown)?;
    let port = port.parse().map_err(|_| unknown())?;
    let first = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut first = TcpStream::connect_timeout(&first, PATIENCE)?;
    first.set_read_timeout(Some(PATIENCE))?;
    first.set_write_timeout(Some(PATIENCE))?;
    first.write_all(secret.as_bytes())?;
    let mut heard = [0; HEARD.len()];
    first.read_exact(&mut heard)?;
    if heard != HEARD {
        return Err(unknown());
    }
    if let Some(link) = link {
        let link = link.text().as_bytes();
        first.write_all(&link[..link.len().min(LONGEST_LINK)])?;
    }
    first.shutdown(Shutdown::Write)
}
