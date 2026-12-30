use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

pub(crate) const UNFINISHED: &str = "tmp";

pub(crate) fn make_folder(folder: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        builder.mode(0o700).create(folder)?;
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))
    }
    #[cfg(not(unix))]
    builder.create(folder)
}

pub(crate) fn write(file: &Path, contents: &[u8]) -> io::Result<()> {
    let unfinished = file.with_extension(UNFINISHED);
    let written = create(&unfinished).and_then(|mut writing| {
        writing.write_all(contents)?;
        writing.sync_all()
    });
    let written = written.and_then(|()| fs::rename(&unfinished, file));
    if written.is_err() {
        fs::remove_file(unfinished).ok();
    }
    written
}

pub(crate) fn write_new(file: &Path, contents: &[u8]) -> io::Result<()> {
    create(file).and_then(|mut writing| writing.write_all(contents))
}

pub(crate) fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn create(file: &Path) -> io::Result<File> {
    remove(file)?;
    create_new(file)
}

pub(crate) fn create_new(file: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(file)
}

#[cfg(target_os = "macos")]
pub(crate) fn leave_out_of_backups(folder: &Path) {
    use rustix::fs::{XattrFlags, setxattr};

    const NAME: &str = "com.apple.metadata:com_apple_backup_excludeItem";
    const BY_THE_BACKUP: &[u8] = b"bplist00\x5f\x10\x11com.apple.backupd\
        \x08\0\0\0\0\0\0\x01\x01\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x1c";
    setxattr(folder, NAME, BY_THE_BACKUP, XattrFlags::empty()).ok();
}

#[cfg(target_os = "linux")]
pub(crate) fn leave_out_of_backups(folder: &Path) {
    const NAME: &str = "CACHEDIR.TAG";
    const SIGNATURE: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55\n";
    write(&folder.join(NAME), SIGNATURE).ok();
}

#[cfg(target_os = "windows")]
pub(crate) fn leave_out_of_backups(_: &Path) {}
