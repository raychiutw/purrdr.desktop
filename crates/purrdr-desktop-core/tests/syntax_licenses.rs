use std::fs;
use std::path::Path;

use two_face::acknowledgement::listing;

fn page() -> String {
    let mut page = String::from(
        "<section>\n<h2>程式碼上色的語法定義 / Syntax Definitions</h2>\n\
         <p>來自 bat,經 two-face 收錄 / From bat, bundled by two-face</p>\n",
    );
    let known = listing();
    let mut licenses: Vec<_> = known.for_syntaxes().iter().collect();
    licenses.sort_by_key(|license| &license.rel_path);
    for license in licenses {
        let source = license.rel_path.to_string_lossy().replace('\\', "/");
        page += &format!("<h3>{}</h3>\n", escaped(&source));
        page += &format!("<pre>{}</pre>\n", escaped(license.text.trim()));
    }
    page + "</section>\n"
}

fn escaped(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[test]
fn the_licenses_page_names_every_syntax_definition() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packaging")
        .join("syntax-licenses.html");
    if std::env::var_os("UPDATE_SYNTAX_LICENSES").is_some() {
        fs::write(&file, page()).expect("寫入語法定義的授權");
    }
    let written = fs::read_to_string(&file).unwrap_or_default();
    let written = written.replace("\r\n", "\n");
    assert!(
        written == page(),
        "執行 UPDATE_SYNTAX_LICENSES=1 cargo test -p purrdr-desktop-core --test main syntax_licenses"
    );
}
