use purrdr_desktop_core::{Language, LanguageChoice};

fn shown(choice: LanguageChoice, system: &[&str]) -> Language {
    let system: Vec<String> = system.iter().map(|tag| tag.to_string()).collect();
    choice.language(&system)
}

#[test]
fn following_the_system_uses_the_first_language_we_have() {
    use Language::{English, TraditionalChinese};
    for (system, expected) in [
        (&["zh-Hant-TW"][..], TraditionalChinese),
        (&["zh-TW"], TraditionalChinese),
        (&["zh_TW.UTF-8"], TraditionalChinese),
        (&["zh-HK"], TraditionalChinese),
        (&["zh-Hant-US", "en-US"], TraditionalChinese),
        (&["ja-JP", "zh-Hant-TW", "en-US"], TraditionalChinese),
        (&["en-GB", "zh-Hant-TW"], English),
        (&["zh-Hans-TW"], English),
        (&["zh-CN"], English),
        (&["fr-FR"], English),
        (&["C"], English),
        (&[], English),
    ] {
        assert_eq!(
            shown(LanguageChoice::System, system),
            expected,
            "{system:?}"
        );
    }
}

#[test]
fn a_chosen_language_ignores_the_system() {
    assert_eq!(
        shown(
            LanguageChoice::Fixed(Language::TraditionalChinese),
            &["en-US"]
        ),
        Language::TraditionalChinese
    );
    assert_eq!(
        shown(LanguageChoice::Fixed(Language::English), &["zh-TW"]),
        Language::English
    );
}
