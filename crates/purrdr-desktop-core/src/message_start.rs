use unicode_segmentation::UnicodeSegmentation as _;

use crate::clean::one_line;

const LONGEST: usize = 60;

const TOKENS: [(&str, usize); 19] = [
    ("sk-ant-", 20),
    ("sk-proj-", 20),
    ("sk-", 20),
    ("github_pat_", 20),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("glpat-", 20),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("xoxa-", 10),
    ("xoxr-", 10),
    ("xoxs-", 10),
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("npm_", 36),
];
const SECRET_NAMES: [&str; 17] = [
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "secret",
    "token",
    "api_key",
    "api-key",
    "apikey",
    "access_key",
    "private_key",
    "credential",
    "authorization",
    "密碼",
    "密鑰",
    "金鑰",
    "憑證",
];
const PEM: &str = "-----BEGIN";
const BEARER: &str = "bearer ";
const WEB_TOKEN: &str = "eyJ";
const SHORTEST_WEB_TOKEN: usize = 20;
const OPAQUE: usize = 32;

pub(crate) fn safe_start(message: &str, host_says_secret: Option<bool>) -> Option<String> {
    let plain = without_marks(message);
    let shown = one_line(&plain);
    let may_be_secret = host_says_secret
        .unwrap_or_else(|| [message, &plain, &shown].into_iter().any(may_hold_secret));
    (!shown.is_empty() && !may_be_secret).then(|| cut(shown))
}

fn cut(line: String) -> String {
    match line.grapheme_indices(true).nth(LONGEST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

fn without_marks(text: &str) -> String {
    let text = without_links(text)
        .replace("~~", "")
        .replace(['*', '`'], "");
    let text = text.replace("__", "");
    text.trim_start_matches(['>', ' ']).to_owned()
}

fn without_links(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        let link = after.split_once("](");
        let link = link.and_then(|(name, link)| Some((name, link.split_once(')')?.1)));
        match link {
            Some((name, after)) => {
                kept.push_str(before.trim_end_matches('!'));
                kept.push_str(name);
                rest = after;
            }
            None => {
                kept.push_str(before);
                kept.push('[');
                rest = after;
            }
        }
    }
    kept + rest
}

fn may_hold_secret(text: &str) -> bool {
    [text, &undisguised(text)].into_iter().any(|text| {
        let low = text.to_lowercase();
        text.contains(PEM)
            || low.contains(BEARER)
            || has_token(text)
            || sets_secret(&low)
            || signs_in_by_link(&low)
            || has_opaque_word(text)
    })
}

fn undisguised(text: &str) -> String {
    let shown = text.chars().filter(|letter| !is_invisible(*letter));
    shown
        .map(|letter| match letter {
            '\u{3000}' => ' ',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(letter) - 0xfee0).unwrap_or(letter),
            '\u{fe55}' | '\u{a789}' | '\u{2236}' => ':',
            '\u{fe66}' | '\u{a78a}' => '=',
            _ => letter,
        })
        .collect()
}

fn is_invisible(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}'
            | '\u{180e}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{feff}'
    ) || letter.is_control() && !matches!(letter, '\n' | '\r' | '\t')
}

fn has_token(text: &str) -> bool {
    let is_part = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
    text.char_indices().any(|(start, _)| {
        let (before, rest) = text.split_at(start);
        let mut tokens = TOKENS.iter();
        let token = tokens.find_map(|(name, least)| Some((rest.strip_prefix(name)?, *least)));
        !before.ends_with(is_part)
            && token.is_some_and(|(rest, least)| {
                rest.chars().take_while(|letter| is_part(*letter)).count() >= least
            })
    })
}

fn sets_secret(low: &str) -> bool {
    SECRET_NAMES.iter().any(|name| {
        low.match_indices(name).any(|(start, _)| {
            let after = &low[start + name.len()..];
            let after = after.trim_start_matches(|letter: char| {
                letter.is_whitespace() || matches!(letter, '"' | '\'' | '`')
            });
            after.starts_with(['=', ':', '：'])
        })
    })
}

fn signs_in_by_link(low: &str) -> bool {
    low.match_indices("://").any(|(start, mark)| {
        let rest = &low[start + mark.len()..];
        let place = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let user = place.split_once('@').map(|(user, _)| user);
        user.is_some_and(|user| user.contains(':'))
    })
}

fn has_opaque_word(text: &str) -> bool {
    let is_part = |letter: char| {
        letter.is_ascii_alphanumeric() || matches!(letter, '+' | '/' | '=' | '_' | '-' | '.')
    };
    text.split(|letter| !is_part(letter)).any(|word| {
        let is_mixed = word.contains(|letter: char| letter.is_ascii_digit())
            && word.contains(|letter: char| letter.is_ascii_alphabetic());
        word.starts_with(WEB_TOKEN) && word.len() >= SHORTEST_WEB_TOKEN
            || is_mixed && word.len() >= OPAQUE
            || word.len() >= OPAQUE * 2
    })
}
