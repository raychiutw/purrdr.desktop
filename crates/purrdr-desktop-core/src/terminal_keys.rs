use std::fmt;

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TerminalKey {
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Right,
    Left,
    Home,
    End,
    PageUp,
    PageDown,
    Insert,
    Delete,
    Function(u8),
    Letter(char),
}

impl fmt::Debug for TerminalKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TerminalKey(..)")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModifiers {
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
}

impl KeyModifiers {
    fn parameter(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.control)
    }
}

impl TerminalKey {
    pub(crate) fn sent(self, modifiers: KeyModifiers, application_cursor: bool) -> String {
        let plain = |text: &str| {
            let escape = if modifiers.alt { "\x1b" } else { "" };
            format!("{escape}{text}")
        };
        let cursor = |letter: char| match modifiers.parameter() {
            1 if application_cursor => format!("\x1bO{letter}"),
            1 => format!("\x1b[{letter}"),
            parameter => format!("\x1b[1;{parameter}{letter}"),
        };
        let numbered = |number: u8| match modifiers.parameter() {
            1 => format!("\x1b[{number}~"),
            parameter => format!("\x1b[{number};{parameter}~"),
        };
        match self {
            Self::Enter => plain("\r"),
            Self::Backspace if modifiers.control => plain("\x08"),
            Self::Backspace => plain("\x7f"),
            Self::Tab if modifiers.shift => "\x1b[Z".into(),
            Self::Tab => plain("\t"),
            Self::Escape => plain("\x1b"),
            Self::Up => cursor('A'),
            Self::Down => cursor('B'),
            Self::Right => cursor('C'),
            Self::Left => cursor('D'),
            Self::Home => cursor('H'),
            Self::End => cursor('F'),
            Self::Insert => numbered(2),
            Self::Delete => numbered(3),
            Self::PageUp => numbered(5),
            Self::PageDown => numbered(6),
            Self::Function(number) => function(number, modifiers.parameter()),
            Self::Letter(letter) if modifiers.control => control(letter)
                .map(|letter| plain(&letter.to_string()))
                .unwrap_or_default(),
            Self::Letter(letter) => plain(&letter.to_string()),
        }
    }
}

fn function(number: u8, parameter: u8) -> String {
    let code = match number {
        1..=4 => {
            let letter = char::from(b'P' + number - 1);
            return match parameter {
                1 => format!("\x1bO{letter}"),
                parameter => format!("\x1b[1;{parameter}{letter}"),
            };
        }
        5 => 15,
        6..=10 => number + 11,
        11 | 12 => number + 12,
        _ => return String::new(),
    };
    match parameter {
        1 => format!("\x1b[{code}~"),
        parameter => format!("\x1b[{code};{parameter}~"),
    }
}

fn control(letter: char) -> Option<char> {
    let code = match letter {
        'a'..='z' | 'A'..='Z' => letter.to_ascii_uppercase() as u8 - b'@',
        '@' | ' ' | '2' => 0x00,
        '[' | '3' => 0x1b,
        '\\' | '|' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '~' | '6' => 0x1e,
        '_' | '-' | '/' | '7' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    };
    Some(code.into())
}

pub(crate) fn pasted(text: &str, brackets: bool) -> Option<String> {
    let text: String = text
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .chars()
        .filter(|letter| !letter.is_control() || matches!(letter, '\r' | '\t'))
        .collect();
    let (start, end) = if brackets {
        (PASTE_START, PASTE_END)
    } else {
        ("", "")
    };
    (!text.is_empty()).then(|| format!("{start}{text}{end}"))
}
