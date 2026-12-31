use purrdr_desktop_core::{Language, Text};

#[test]
fn every_text_is_written_in_both_languages() {
    for text in Text::ALL {
        let english = text.in_language(Language::English);
        let chinese = text.in_language(Language::TraditionalChinese);
        assert!(!english.trim().is_empty(), "{text:?} 缺英文");
        assert!(!has_chinese(english), "{text:?} 的英文有中文字");
        assert!(!english.contains('\''), "{text:?} 的英文要用彎撇號");
        if matches!(
            text,
            Text::Tools
                | Text::WorkspaceNamed
                | Text::YouShouldKnow
                | Text::WorkflowRun
                | Text::CountOfTotal
                | Text::TransferProgress
                | Text::EndedSentence
                | Text::NamedInQuotes
                | Text::FileFolderOnHost
                | Text::ShellNumbered
                | Text::ShellOnHost
                | Text::GitHubTokenFound
                | Text::GitLabTokenFound
                | Text::NpmTokenFound
                | Text::HuggingFaceTokenFound
                | Text::SlackTokenFound
                | Text::JwtFound
        ) {
            continue;
        }
        assert!(has_chinese(chinese), "{text:?} 缺繁體中文");
    }
}

#[test]
fn the_empty_window_says_what_purrdr_is_for() {
    assert_eq!(
        Text::NoHosts.in_language(Language::English),
        "Watch Your Agents Work from Your Computer"
    );
    assert_eq!(
        Text::NoHosts.in_language(Language::TraditionalChinese),
        "從電腦看著 Agent 工作"
    );
}

fn has_chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}
