use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../packaging/icons/purrdr.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").expect("cargo 會提供版號");
    let numbers = version.split('.').collect::<Vec<_>>().join(",");
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo 會提供位置"))
        .join("../../packaging/icons/purrdr.ico")
        .display()
        .to_string()
        .replace('\\', "/");
    let resource = PathBuf::from(env::var("OUT_DIR").expect("cargo 會提供位置")).join("purrdr.rc");
    fs::write(
        &resource,
        format!(
            r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "raychiutw"
      VALUE "FileDescription", "Purrdr"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "purrdr-desktop"
      VALUE "OriginalFilename", "purrdr-desktop.exe"
      VALUE "ProductName", "Purrdr"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 0x4B0
  END
END
"#
        ),
    )
    .expect("寫不出 Windows 資源");
    embed_resource::compile(resource, embed_resource::NONE)
        .manifest_required()
        .expect("Windows 資源編譯失敗");
}
