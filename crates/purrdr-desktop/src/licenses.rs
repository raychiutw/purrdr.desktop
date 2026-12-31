use std::path::PathBuf;

const FILE_NAME: &str = "THIRD-PARTY-LICENSES.html";

pub fn file() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    let folder = program.parent()?;
    [folder.to_path_buf(), folder.join("../Resources")]
        .into_iter()
        .map(|folder| folder.join(FILE_NAME))
        .find(|file| file.is_file())
}
