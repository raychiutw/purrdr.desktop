use std::{fs, io};

fn main() -> io::Result<()> {
    let folder = purrdr_desktop_icons::folder();
    fs::create_dir_all(&folder)?;
    for (name, content) in purrdr_desktop_icons::files() {
        fs::write(folder.join(name), content)?;
    }
    Ok(())
}
