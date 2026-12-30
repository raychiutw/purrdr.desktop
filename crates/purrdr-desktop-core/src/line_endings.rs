#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineEnding {
    #[default]
    Lf,
    Crlf,
    Mixed,
}

const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Default)]
pub(crate) struct Written {
    has_mark: bool,
    lines: Vec<(String, bool)>,
}

impl Written {
    pub fn of(text: &str) -> Self {
        let unmarked = text.strip_prefix(BYTE_ORDER_MARK);
        let lines = unmarked.unwrap_or(text).split('\n');
        let lines = lines.map(|line| match line.strip_suffix('\r') {
            Some(line) => (line.to_owned(), true),
            None => (line.to_owned(), false),
        });
        let mut written = Self {
            has_mark: unmarked.is_some(),
            lines: lines.collect(),
        };
        if let Some((line, is_crlf)) = written.lines.last_mut()
            && *is_crlf
        {
            line.push('\r');
            *is_crlf = false;
        }
        written
    }

    pub fn shown(&self) -> String {
        let lines: Vec<_> = self.lines.iter().map(|(line, _)| line.as_str()).collect();
        lines.join("\n")
    }

    pub fn ending(&self) -> LineEnding {
        let ended = &self.lines[..self.lines.len().saturating_sub(1)];
        let crlf = ended.iter().filter(|(_, is_crlf)| *is_crlf).count();
        match crlf {
            0 => LineEnding::Lf,
            crlf if crlf == ended.len() => LineEnding::Crlf,
            _ => LineEnding::Mixed,
        }
    }

    pub fn edited(&self, text: &str) -> String {
        let new: Vec<_> = text.split('\n').collect();
        let old = &self.lines;
        let is_same = |(new, old): &(&&str, &(String, bool))| **new == old.0;
        let before = new.iter().zip(old).take_while(is_same).count();
        let room = new.len().min(old.len()) - before;
        let after = new.iter().rev().zip(old.iter().rev());
        let after = after.take(room).take_while(is_same).count();
        let ended = &old[..old.len().saturating_sub(1)];
        let crlf = ended.iter().filter(|(_, is_crlf)| *is_crlf).count();
        let mostly_crlf = crlf * 2 > ended.len();
        let mut whole = String::with_capacity(text.len() + new.len());
        if self.has_mark {
            whole.push(BYTE_ORDER_MARK);
        }
        let last = new.len() - 1;
        for (place, line) in new.iter().enumerate() {
            whole.push_str(line);
            if place == last {
                break;
            }
            let same = if place < before {
                Some(place)
            } else if place >= new.len() - after {
                Some(place + old.len() - new.len())
            } else {
                None
            };
            let same = same.filter(|same| same + 1 < old.len());
            let is_crlf = same.map_or(mostly_crlf, |same| old[same].1);
            whole.push_str(if is_crlf { "\r\n" } else { "\n" });
        }
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untouched_lines_keep_their_endings_and_new_ones_follow_the_rest() {
        for (was, edited, expected) in [
            ("a\r\nb\r\n", "a\nx\nb\n", "a\r\nx\r\nb\r\n"),
            ("a\nb\n", "a\nx\nb\n", "a\nx\nb\n"),
            ("a\r\nb\nc\r\n", "a\nb\nc\nd\n", "a\r\nb\nc\r\nd\r\n"),
            ("a\nb\r\nc\n", "b\nc\n", "b\r\nc\n"),
            ("\u{feff}a\r\nb", "a\nb\nc", "\u{feff}a\r\nb\r\nc"),
            ("", "a\nb", "a\nb"),
            ("a\r", "a\r", "a\r"),
        ] {
            assert_eq!(Written::of(was).edited(edited), expected, "{was:?}");
        }
    }

    #[test]
    fn a_file_that_was_not_edited_is_written_back_as_it_was() {
        for text in ["a\r\nb\nc\r\n", "\u{feff}x\r\n", "\n\n", "", "a\rb\r\n"] {
            let written = Written::of(text);
            assert_eq!(written.edited(&written.shown()), text);
        }
        assert_eq!(Written::of("a\r\nb\r\n").ending(), LineEnding::Crlf);
        assert_eq!(Written::of("a\nb\r\n").ending(), LineEnding::Mixed);
        assert_eq!(Written::of("a").ending(), LineEnding::Lf);
    }
}
