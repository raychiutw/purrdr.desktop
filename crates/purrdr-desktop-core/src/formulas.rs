use std::ops::Range;

use serde::{Deserialize, Serialize};

const FENCES: [u8; 2] = [b'`', b'~'];
const MARK: char = '\u{f8f0}';
const LONGEST: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Formula {
    pub source: String,
    pub stands_alone: bool,
}

impl Formula {
    pub fn written(&self) -> String {
        match self.stands_alone {
            true => format!("$${}$$", self.source),
            false => format!("${}$", self.source),
        }
    }

    pub fn is_too_long(&self) -> bool {
        self.source.len() > LONGEST
    }

    fn marked(&self) -> String {
        let kind = if self.stands_alone { 'b' } else { 'i' };
        let mut marked = format!("`{MARK}{kind}");
        for byte in self.source.bytes() {
            marked.push_str(&format!("{byte:02x}"));
        }
        marked.push('`');
        marked
    }
}

pub fn formula_in_code(code: &str) -> Option<Formula> {
    let mut marked = code.strip_prefix(MARK)?.chars();
    let stands_alone = marked.next()? == 'b';
    let digits = marked.as_str().as_bytes();
    let bytes = digits.chunks(2).map(|pair| {
        let pair = std::str::from_utf8(pair).ok()?;
        u8::from_str_radix(pair, 16).ok()
    });
    let source = String::from_utf8(bytes.collect::<Option<_>>()?).ok()?;
    Some(Formula {
        source,
        stands_alone,
    })
}

pub fn formulas_in(text: &str) -> Vec<Formula> {
    let parts = text.split('`');
    parts.filter_map(formula_in_code).collect()
}

pub fn without_formula_marks(text: &str) -> String {
    if !text.contains(MARK) {
        return text.to_owned();
    }
    let mut plain = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(&format!("`{MARK}")) {
        plain.push_str(&rest[..start]);
        let marked = &rest[start + 1..];
        let end = marked.find('`').unwrap_or(marked.len());
        match formula_in_code(&marked[..end]) {
            Some(formula) => plain.push_str(&formula.written()),
            None => plain.push_str(&rest[start..=start + end]),
        }
        rest = marked.get(end + 1..).unwrap_or_default();
    }
    plain.push_str(rest);
    plain
}

pub(crate) fn mark_formulas(text: &str) -> String {
    let mut marked = String::with_capacity(text.len());
    let mut done = 0;
    for (place, formula) in found(text) {
        marked.push_str(&text[done..place.start]);
        marked.push_str(&formula.marked());
        done = place.end;
    }
    marked.push_str(&text[done..]);
    marked
}

fn found(text: &str) -> Vec<(Range<usize>, Formula)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let starts_line = at == 0 || bytes[at - 1] == b'\n';
        if starts_line && let Some(end) = fenced(bytes, at) {
            at = end;
            continue;
        }
        let formula = match bytes[at] {
            b'`' => {
                at = after_code(bytes, at);
                continue;
            }
            b'\\' => bracketed(text, at),
            b'$' => in_dollars(text, at),
            _ => {
                at += 1;
                continue;
            }
        };
        match formula {
            Some((end, formula)) => {
                found.push((at..end, formula));
                at = end;
            }
            None if bytes[at] == b'\\' || bytes.get(at + 1) == Some(&b'$') => at += 2,
            None => at += 1,
        }
    }
    found
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    let rest = bytes.get(from..).unwrap_or_default();
    let end = rest.iter().position(|byte| *byte == b'\n');
    end.map_or(bytes.len(), |end| from + end)
}

fn fence(bytes: &[u8], line: usize) -> Option<(u8, usize)> {
    let rest = &bytes[line..];
    let indent = rest.iter().take(3).take_while(|byte| **byte == b' ');
    let rest = &rest[indent.count()..];
    let mark = *rest.first().filter(|mark| FENCES.contains(mark))?;
    let count = rest.iter().take_while(|byte| **byte == mark).count();
    (count >= 3).then_some((mark, count))
}

fn fenced(bytes: &[u8], line: usize) -> Option<usize> {
    let (mark, count) = fence(bytes, line)?;
    let mut end = line_end(bytes, line);
    while end + 1 < bytes.len() {
        let next = end + 1;
        end = line_end(bytes, next);
        if fence(bytes, next).is_some_and(|(closing, length)| closing == mark && length >= count) {
            return Some((end + 1).min(bytes.len()));
        }
    }
    Some(bytes.len())
}

fn after_code(bytes: &[u8], at: usize) -> usize {
    let run = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|byte| **byte == b'`')
            .count()
    };
    let opening = run(at);
    let mut next = at + opening;
    while next < bytes.len() {
        if bytes[next] != b'`' {
            next += 1;
            continue;
        }
        let closing = run(next);
        next += closing;
        if closing == opening {
            return next;
        }
    }
    at + opening
}

fn bracketed(text: &str, at: usize) -> Option<(usize, Formula)> {
    let bytes = text.as_bytes();
    let (closing, stands_alone) = match bytes.get(at + 1)? {
        b'(' => (b')', false),
        b'[' => (b']', true),
        _ => return None,
    };
    let mut next = at + 2;
    while next + 1 < bytes.len() {
        match (bytes[next], bytes[next + 1]) {
            (b'\\', letter) if letter == closing => {
                return formula(&text[at + 2..next], stands_alone).map(|it| (next + 2, it));
            }
            (b'\\', _) => next += 2,
            _ => next += 1,
        }
    }
    None
}

fn in_dollars(text: &str, at: usize) -> Option<(usize, Formula)> {
    let bytes = text.as_bytes();
    if bytes.get(at + 1) == Some(&b'$') {
        let mut next = at + 2;
        while next + 1 < bytes.len() {
            match (bytes[next], bytes[next + 1]) {
                (b'\\', _) => next += 2,
                (b'$', b'$') => {
                    return formula(&text[at + 2..next], true).map(|it| (next + 2, it));
                }
                _ => next += 1,
            }
        }
        return None;
    }
    if is_space(*bytes.get(at + 1)?) {
        return None;
    }
    let mut next = at + 1;
    while next < bytes.len() {
        match bytes[next] {
            b'\n' => return None,
            b'\\' => next += 2,
            b'$' => {
                let is_amount = bytes.get(next + 1).is_some_and(u8::is_ascii_digit);
                if is_space(bytes[next - 1]) || is_amount {
                    return None;
                }
                return formula(&text[at + 1..next], false).map(|it| (next + 1, it));
            }
            _ => next += 1,
        }
    }
    None
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
}

fn formula(source: &str, stands_alone: bool) -> Option<Formula> {
    let source = source.trim();
    (!source.is_empty()).then(|| Formula {
        source: source.to_owned(),
        stands_alone,
    })
}
