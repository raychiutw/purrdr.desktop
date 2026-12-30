use std::fmt::Write as _;
use std::ops::Range;

const SCHEME: &str = "purrdr-host-path";
const QUOTES: [(char, char); 4] = [('"', '"'), ('“', '”'), ('「', '」'), ('『', '』')];
const ENDS: &str = "`\"'<>|*[]{},;:「」『』（）【】《》〈〉“”‘’，。、；：！？";
const GOES_ON: &str = "/\\.~-_$%@+&#";
const NOT_IN_WINDOWS: &str = "<>:\"|?*";

pub(crate) fn paths_in(text: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(letter) = text[at..].chars().next() {
        if letter == '`' {
            let run = ticks(&text[at..]);
            let inside = at + run;
            let Some(end) = closing_ticks(text, inside, run) else {
                at = inside;
                continue;
            };
            let code = &text[inside..end];
            let is_padded = code.len() >= 2 && code.starts_with(' ') && code.ends_with(' ');
            let padding = usize::from(is_padded && !code.trim_matches(' ').is_empty());
            let start = inside + padding;
            found.extend(whole_path(&text[start..end - padding]).map(|path| spot(start, path)));
            at = end + run;
            continue;
        }
        if let Some((_, closing)) = QUOTES.iter().find(|(opening, _)| *opening == letter) {
            let start = at + letter.len_utf8();
            let end = text[start..].find([*closing, '\n']).map(|end| start + end);
            let end = end.filter(|end| text[*end..].starts_with(*closing));
            if let Some(end) = end
                && let Some(path) = whole_path(&text[start..end])
            {
                found.push(spot(start, path));
                at = end + closing.len_utf8();
                continue;
            }
        }
        if let Some(end) = bare_end(text, at)
            && is_path(&text[at..end], false)
        {
            found.push((at..end, text[at..end].to_owned()));
            at = end;
            continue;
        }
        at += letter.len_utf8();
    }
    found
}

pub(crate) fn link_to(path: &str) -> String {
    let mut link = format!("{SCHEME}:");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            link.push(char::from(byte));
        } else {
            let _ = write!(link, "%{byte:02X}");
        }
    }
    link
}

pub fn path_in_link(link: &str) -> Option<String> {
    let mut rest = link.strip_prefix(SCHEME)?.strip_prefix(':')?;
    let mut bytes = Vec::with_capacity(rest.len());
    while let Some(first) = rest.bytes().next() {
        if first == b'%' {
            bytes.push(u8::from_str_radix(rest.get(1..3)?, 16).ok()?);
            rest = &rest[3..];
        } else {
            bytes.push(first);
            rest = rest.get(1..)?;
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    is_path(&path, true).then_some(path)
}

pub fn without_path_links(text: &str) -> String {
    let opening = format!("]({SCHEME}:");
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(middle) = rest.find(&opening) {
        let (before, after) = rest.split_at(middle);
        match before.rfind('[') {
            Some(start) => {
                plain.push_str(&before[..start]);
                plain.push_str(&before[start + 1..]);
            }
            None => plain.push_str(before),
        }
        rest = after.find(')').map_or("", |end| &after[end + 1..]);
    }
    plain.push_str(rest);
    plain
}

pub(crate) fn whole_path(text: &str) -> Option<&str> {
    let mut path = text;
    for _ in 0..2 {
        let line = path.rsplit_once(':');
        let is_line =
            |digits: &str| !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit());
        match line {
            Some((before, digits)) if is_line(digits) => path = before,
            _ => break,
        }
    }
    is_path(path, true).then_some(path)
}

pub(crate) fn is_on_a_drive(path: &str) -> bool {
    let mut letters = path.chars();
    letters
        .next()
        .is_some_and(|drive| drive.is_ascii_alphabetic())
        && letters.next() == Some(':')
        && matches!(letters.next(), Some('\\' | '/'))
}

fn spot(start: usize, path: &str) -> (Range<usize>, String) {
    (start..start + path.len(), path.to_owned())
}

fn ticks(text: &str) -> usize {
    text.len() - text.trim_start_matches('`').len()
}

fn closing_ticks(text: &str, from: usize, run: usize) -> Option<usize> {
    let mut at = from;
    loop {
        at += text[at..].find('`')?;
        let length = ticks(&text[at..]);
        if length == run {
            return Some(at);
        }
        at += length;
    }
}

fn bare_end(text: &str, at: usize) -> Option<usize> {
    let before = text[..at].chars().next_back();
    if before.is_some_and(|before| before.is_ascii_alphanumeric() || GOES_ON.contains(before)) {
        return None;
    }
    let rest = &text[at..];
    let start = match is_on_a_drive(rest) {
        true => 2,
        false if rest.starts_with('/') => 0,
        false => return None,
    };
    let is_end =
        |letter: char| letter.is_whitespace() || letter.is_control() || ENDS.contains(letter);
    let end = rest[start..].find(is_end);
    let mut path = &rest[..end.map_or(rest.len(), |end| start + end)];
    while let Some(last) = path.chars().next_back() {
        let count = |wanted: char| path.chars().filter(|letter| *letter == wanted).count();
        let is_extra = ".!?".contains(last) || last == ')' && count(')') > count('(');
        if !is_extra {
            break;
        }
        path = &path[..path.len() - last.len_utf8()];
    }
    Some(at + path.len())
}

fn is_path(text: &str, may_have_spaces: bool) -> bool {
    let is_wrong = |letter: char| {
        letter.is_control() || letter.is_whitespace() && !(may_have_spaces && letter == ' ')
    };
    if text.starts_with(' ') || text.ends_with(' ') || text.contains(is_wrong) {
        return false;
    }
    let (parts, least): (Vec<_>, _) = if is_on_a_drive(text) {
        if text[2..].contains(|letter| NOT_IN_WINDOWS.contains(letter)) {
            return false;
        }
        (text[3..].split(['\\', '/']).collect(), 1)
    } else if let Some(rest) = text.strip_prefix('/') {
        (rest.split('/').collect(), 2)
    } else {
        return false;
    };
    let is_right =
        |part: &&str| !part.is_empty() && *part != "." && *part != ".." && !part.contains(':');
    parts.len() >= least && parts.iter().all(is_right)
}
