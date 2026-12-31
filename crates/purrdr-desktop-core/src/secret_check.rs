use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

use crate::counterpart::Counterpart;
use crate::{Action, AttachmentId, Viewer};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretKind {
    PrivateKey,
    GitHubToken,
    SkKey,
    AwsKey,
    GitLabToken,
    NpmToken,
    HuggingFaceToken,
    SlackToken,
    GoogleApiKey,
    Jwt,
    Password,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretFinding {
    pub kind: SecretKind,
    pub line: usize,
    pub is_quoted: bool,
}

#[derive(PartialEq, Eq)]
pub(crate) struct ToCheck {
    pub text: String,
    pub is_quoted: bool,
}

pub(crate) struct Held {
    pub viewer: Viewer,
    pub action: Action,
    pub texts: Vec<ToCheck>,
    pub files: Vec<AttachmentId>,
    pub to: Option<Counterpart>,
    pub findings: Vec<SecretFinding>,
}

impl fmt::Debug for Held {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Held(..)")
    }
}

impl From<String> for ToCheck {
    fn from(text: String) -> Self {
        Self {
            text,
            is_quoted: false,
        }
    }
}

pub(crate) fn secrets_in(to_check: &ToCheck) -> Vec<SecretFinding> {
    let lines = to_check.text.split('\n').zip(1..);
    let found = lines.flat_map(|(text, line)| {
        let rules = RULES.iter().filter(move |rule| rule.is_in(text));
        rules.map(move |rule| SecretFinding {
            kind: rule.kind,
            line,
            is_quoted: to_check.is_quoted,
        })
    });
    found.collect()
}

struct Rule {
    kind: SecretKind,
    patterns: Vec<Pattern>,
    accepts: fn(&str) -> bool,
}

struct Pattern {
    regex: Regex,
    never_after: fn(char) -> bool,
    never_before: fn(char) -> bool,
}

impl Rule {
    fn is_in(&self, line: &str) -> bool {
        let accepts = |found: &str| (self.accepts)(found);
        self.patterns
            .iter()
            .any(|pattern| pattern.is_in(line, accepts))
    }
}

impl Pattern {
    fn is_in(&self, line: &str, accepts: impl Fn(&str) -> bool) -> bool {
        let mut from = 0;
        while let Some(found) = self.regex.captures_at(line, from) {
            let whole = found.get_match();
            let before = line[..whole.start()].chars().next_back();
            let after = line[whole.end()..].chars().next();
            let is_alone =
                !before.is_some_and(self.never_after) && !after.is_some_and(self.never_before);
            if !is_alone {
                let first = whole.as_str().chars().next().map_or(1, char::len_utf8);
                from = whole.start() + first;
                continue;
            }
            let value = found.iter().skip(1).flatten().next().unwrap_or(whole);
            if accepts(value.as_str()) {
                return true;
            }
            from = whole.end();
        }
        false
    }
}

fn letter_or_digit(letter: char) -> bool {
    letter.is_ascii_alphanumeric()
}

fn word(letter: char) -> bool {
    letter_or_digit(letter) || letter == '_'
}

fn word_or_dash(letter: char) -> bool {
    word(letter) || letter == '-'
}

fn base64(letter: char) -> bool {
    letter_or_digit(letter) || matches!(letter, '/' | '+' | '=')
}

fn never(_: char) -> bool {
    false
}

fn has_letters_and_digits(key: &str) -> bool {
    key.contains(|letter: char| letter.is_numeric()) && key.chars().skip(3).any(char::is_alphabetic)
}

fn is_a_value(raw: &str) -> bool {
    let quoted = ['"', '\''].into_iter().find_map(|quote| {
        let inside = raw.strip_prefix(quote)?;
        inside.get(..inside.len().checked_sub(1)?)
    });
    let value = quoted.unwrap_or(raw);
    value.chars().count() >= 4
        && !value.starts_with(['$', '<', '{', '%'])
        && !value.chars().all(|letter| matches!(letter, '*' | '•'))
}

static RULES: LazyLock<Vec<Rule>> = LazyLock::new(|| {
    use SecretKind::{
        AwsKey, GitHubToken, GitLabToken, GoogleApiKey, HuggingFaceToken, Jwt, NpmToken, Password,
        PrivateKey, SkKey, SlackToken,
    };
    let pattern = |regex: &str, never_after, never_before| Pattern {
        regex: Regex::new(regex).expect("固定的規則"),
        never_after,
        never_before,
    };
    let rule = |kind, patterns| Rule {
        kind,
        patterns,
        accepts: |_| true,
    };
    let name = r#"(?i)(?:[a-z0-9]+_)*(?:password|passwd|pwd)["']?\s*"#;
    let quoted = r#""[^"]*"|'[^']*'"#;
    let set = format!(r"{name}=(?:\s+({quoted}|\S+)|({quoted}|[^=\s]\S*))");
    let listed = format!(r"{name}:\s*({quoted})");
    vec![
        rule(
            PrivateKey,
            vec![pattern(
                r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY(?: BLOCK)?-----",
                never,
                never,
            )],
        ),
        rule(
            GitHubToken,
            vec![
                pattern("gh[pousr]_[A-Za-z0-9]{36,}", word, never),
                pattern("github_pat_[A-Za-z0-9_]{22,}", word, never),
            ],
        ),
        Rule {
            accepts: has_letters_and_digits,
            ..rule(
                SkKey,
                vec![pattern(
                    "(?:sk[-_]|rk_(?:live|test)_)[A-Za-z0-9_-]{20,}",
                    word_or_dash,
                    never,
                )],
            )
        },
        rule(
            AwsKey,
            vec![
                pattern(
                    "(?:AKIA|ASIA)[A-Z0-9]{16}",
                    letter_or_digit,
                    letter_or_digit,
                ),
                pattern(
                    r#"(?i)aws_secret_access_key["']?\s*[=:]\s*["']?[a-z0-9/+=]{40}"#,
                    never,
                    base64,
                ),
            ],
        ),
        rule(
            GitLabToken,
            vec![pattern("glpat-[A-Za-z0-9_-]{20,}", word_or_dash, never)],
        ),
        rule(
            NpmToken,
            vec![pattern("npm_[A-Za-z0-9]{36}", word, letter_or_digit)],
        ),
        rule(
            HuggingFaceToken,
            vec![pattern("hf_[A-Za-z]{34,}", word, word)],
        ),
        rule(
            SlackToken,
            vec![
                pattern("xox[abposr]-[A-Za-z0-9-]{10,}", letter_or_digit, never),
                pattern(
                    r"https://hooks\.slack\.com/services/T[A-Za-z0-9]+/B[A-Za-z0-9]+/[A-Za-z0-9]{16,}",
                    never,
                    never,
                ),
            ],
        ),
        rule(
            GoogleApiKey,
            vec![pattern("AIza[0-9A-Za-z_-]{35}", word_or_dash, word_or_dash)],
        ),
        rule(
            Jwt,
            vec![pattern(
                r"eyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}",
                word_or_dash,
                never,
            )],
        ),
        Rule {
            accepts: is_a_value,
            ..rule(
                Password,
                vec![
                    pattern(&set, letter_or_digit, never),
                    pattern(&listed, letter_or_digit, never),
                ],
            )
        },
    ]
});
