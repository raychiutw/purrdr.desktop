use std::iter::Peekable;
use std::str::Chars;

const ESCAPE: char = '\u{1b}';
const LONGEST_COMMAND: usize = 1024;

pub(crate) fn clean(text: &str) -> String {
    let mut cleaned = String::with_capacity(text.len());
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        match letter {
            '\n' | '\t' => cleaned.push(letter),
            '\r' => {
                letters.next_if_eq(&'\n');
                cleaned.push('\n');
            }
            '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}' => cleaned.push('\n'),
            ESCAPE => skip_command(&mut letters),
            _ if letter.is_control() || misleads(letter) => {}
            _ => cleaned.push(letter),
        }
    }
    cleaned
}

fn misleads(letter: char) -> bool {
    matches!(
        letter,
        '\u{61c}'
            | '\u{200b}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{206a}'..='\u{206f}'
            | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}'
    )
}

fn skip_command(letters: &mut Peekable<Chars<'_>>) {
    match letters.peek() {
        Some('[') => {
            letters.next();
            while letters
                .next_if(|letter| (' '..='?').contains(letter))
                .is_some()
            {}
            letters.next_if(|letter| ('@'..='~').contains(letter));
        }
        Some(']') => {
            let rest: Vec<char> = letters.clone().take(LONGEST_COMMAND).collect();
            let bell = rest.iter().position(|letter| *letter == '\u{7}');
            let finish = rest.windows(2).position(|pair| pair == [ESCAPE, '\\']);
            let bell = bell.map(|end| end + 1);
            let finish = finish.map(|end| end + 2);
            if let Some(length) = bell.into_iter().chain(finish).min() {
                letters.nth(length - 1);
            }
        }
        Some('@'..='~') => {
            letters.next();
        }
        _ => {}
    }
}

pub fn opens_outside(link: &str) -> bool {
    let Some((scheme, rest)) = link.split_once(':') else {
        return false;
    };
    let rest = match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.strip_prefix("//"),
        "mailto" => Some(rest),
        _ => None,
    };
    let is_odd = |letter: char| letter.is_whitespace() || letter.is_control();
    rest.is_some_and(|rest| !rest.is_empty() && !rest.contains(is_odd))
}
