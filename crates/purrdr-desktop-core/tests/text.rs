use purrdr_desktop_core::{Language, Text};

#[test]
fn every_text_is_written_in_both_languages() {
    for text in Text::ALL {
        let english = text.in_language(Language::English);
        let chinese = text.in_language(Language::TraditionalChinese);
        assert!(!english.trim().is_empty(), "{text:?} 缺英文");
        assert!(!has_chinese(english), "{text:?} 的英文有中文字");
        assert!(has_chinese(chinese), "{text:?} 缺繁體中文");
    }
}

#[test]
fn the_empty_window_says_there_is_no_host() {
    assert_eq!(Text::NoHosts.in_language(Language::English), "No Hosts Yet");
    assert_eq!(
        Text::NoHosts.in_language(Language::TraditionalChinese),
        "還沒有主機"
    );
}

fn has_chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}
