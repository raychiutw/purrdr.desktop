use std::ops::Range;
use std::sync::LazyLock;

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};
use syntect::util::LinesWithEndings;

use crate::Token;

const LONGEST_CODE: usize = 64 * 1024;
const LONGEST_LINE: usize = 2000;

static LANGUAGES: LazyLock<SyntaxSet> = LazyLock::new(two_face::syntax::extra_newlines);

static MEANINGS: LazyLock<Vec<(Scope, Option<Token>)>> = LazyLock::new(|| {
    let meanings = [
        ("comment", Some(Token::SyntaxComment)),
        ("string", Some(Token::SyntaxString)),
        ("constant.character", Some(Token::SyntaxString)),
        ("constant.numeric", Some(Token::SyntaxNumber)),
        ("constant", Some(Token::SyntaxLiteral)),
        ("keyword.operator.word", Some(Token::SyntaxKeyword)),
        ("keyword.operator", None),
        ("keyword", Some(Token::SyntaxKeyword)),
        ("storage", Some(Token::SyntaxKeyword)),
        ("entity.name.function", Some(Token::SyntaxFunction)),
        ("support.function", Some(Token::SyntaxFunction)),
        ("variable.function", Some(Token::SyntaxFunction)),
        ("entity.name.tag", Some(Token::SyntaxKeyword)),
        ("entity.name", Some(Token::SyntaxType)),
        ("support.type", Some(Token::SyntaxType)),
        ("support.class", Some(Token::SyntaxType)),
        ("support", Some(Token::SyntaxBuiltIn)),
        ("entity.other.attribute-name", Some(Token::SyntaxAttribute)),
        ("variable.annotation", Some(Token::SyntaxAttribute)),
        ("meta.annotation", Some(Token::SyntaxAttribute)),
        ("variable.language", Some(Token::SyntaxBuiltIn)),
        ("variable.parameter", Some(Token::SyntaxVariable)),
        (
            "variable.other.readwrite.shell",
            Some(Token::SyntaxVariable),
        ),
        ("markup.inserted", Some(Token::SyntaxFunction)),
        ("markup.deleted", Some(Token::SyntaxString)),
        ("meta.diff", Some(Token::SyntaxMeta)),
        ("meta.preprocessor", Some(Token::SyntaxMeta)),
    ];
    let meanings = meanings.into_iter();
    meanings
        .filter_map(|(scope, token)| Some((Scope::new(scope).ok()?, token)))
        .collect()
});

pub(crate) fn colors(language: &str, text: &str) -> Vec<(Range<usize>, Token)> {
    let mut colors: Vec<(Range<usize>, Token)> = Vec::new();
    let name = match language.to_ascii_lowercase().as_str() {
        "shell" | "zsh" | "console" => "bash",
        "golang" => "go",
        "jsonc" | "json5" => "json",
        "docker" => "dockerfile",
        _ => language,
    };
    let Some(syntax) = LANGUAGES.find_syntax_by_token(name) else {
        return colors;
    };
    if text.len() > LONGEST_CODE {
        return colors;
    }
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut start = 0;
    let with_end = format!("{text}\n");
    for line in LinesWithEndings::from(&with_end) {
        let end = start + line.len();
        if line.len() > LONGEST_LINE {
            start = end;
            continue;
        }
        let Ok(changes) = state.parse_line(line, &LANGUAGES) else {
            break;
        };
        let mut from = start;
        for (place, change) in changes {
            color(&mut colors, from..(start + place).min(end - 1), &stack);
            from = start + place;
            if stack.apply(&change).is_err() {
                return colors;
            }
        }
        color(&mut colors, from..end - 1, &stack);
        start = end;
    }
    colors
}

fn color(colors: &mut Vec<(Range<usize>, Token)>, place: Range<usize>, stack: &ScopeStack) {
    let meaning = |scope: &Scope| {
        let mut meanings = MEANINGS.iter();
        meanings.find(|(meaning, _)| meaning.is_prefix_of(*scope))
    };
    let mut scopes = stack.as_slice().iter().rev();
    let Some((_, Some(token))) = scopes.find_map(meaning) else {
        return;
    };
    if place.is_empty() {
        return;
    }
    match colors.last_mut() {
        Some((last, of)) if last.end == place.start && of == token => last.end = place.end,
        _ => colors.push((place, *token)),
    }
}
