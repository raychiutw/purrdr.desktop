use std::iter::Peekable;
use std::str::Chars;

use unicode_properties::UnicodeEmoji as _;
use unicode_width::UnicodeWidthChar as _;

const ESCAPE: char = '\u{1b}';
const LONGEST_COMMAND: usize = 1024;
const JOINER: char = '\u{200d}';
const EMOJI_STYLE: char = '\u{fe0f}';
const KEYCAP: char = '\u{20e3}';
const BLACK_FLAG: char = '\u{1f3f4}';
const FLAG_TAGS: [&str; 3] = [
    "\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    "\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
];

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
            BLACK_FLAG => {
                cleaned.push(letter);
                for tag in flag_tags(letters.clone()).unwrap_or_default().chars() {
                    cleaned.push(tag);
                    letters.next();
                }
            }
            _ if letter.is_control() || is_hidden(letter) && !shapes_others(letter) => {}
            _ => cleaned.push(letter),
        }
    }
    cleaned
}

pub fn one_line(text: &str) -> String {
    clean(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn cut_to(columns: usize, text: &str) -> String {
    let line = one_line(text);
    let mut used = 0;
    let cut = line.char_indices().find(|(_, letter)| {
        used += letter.width().unwrap_or_default();
        used > columns
    });
    match cut {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

pub(crate) fn hides_letters(text: &str) -> bool {
    let is_shown = |letter: &char| !letter.is_whitespace();
    let kept = clean(text);
    kept.chars().filter(is_shown).count() != text.chars().filter(is_shown).count()
        || shapes_out_of_place(text)
}

fn shapes_out_of_place(text: &str) -> bool {
    let letters: Vec<char> = text.chars().collect();
    let at = |index: usize| letters.get(index).copied();
    letters.iter().enumerate().any(|(index, letter)| {
        let before = index.checked_sub(1).and_then(at);
        let after = at(index + 1);
        match *letter {
            EMOJI_STYLE => {
                !(before.is_some_and(is_emoji)
                    || before.is_some_and(is_on_a_key) && after == Some(KEYCAP))
            }
            JOINER => {
                let joined = match before {
                    Some(EMOJI_STYLE) => index.checked_sub(2).and_then(at),
                    before => before,
                };
                !(joined.is_some_and(is_emoji) && after.is_some_and(is_emoji))
            }
            letter => shapes_others(letter),
        }
    })
}

fn is_emoji(letter: char) -> bool {
    letter.is_emoji_char() && !is_on_a_key(letter)
}

fn is_on_a_key(letter: char) -> bool {
    matches!(letter, '0'..='9' | '#' | '*')
}

fn flag_tags(letters: Peekable<Chars<'_>>) -> Option<&'static str> {
    let mut flags = FLAG_TAGS.into_iter();
    flags.find(|tags| letters.clone().take(tags.chars().count()).eq(tags.chars()))
}

fn shapes_others(letter: char) -> bool {
    matches!(
        letter,
        '\u{180b}'..='\u{180d}'
            | '\u{180f}'
            | '\u{200c}'
            | JOINER
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{e0100}'..='\u{e01ef}'
    )
}

fn is_hidden(letter: char) -> bool {
    matches!(
        letter,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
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
