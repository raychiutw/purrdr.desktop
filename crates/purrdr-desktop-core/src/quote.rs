use std::sync::Arc;

#[derive(Clone, PartialEq, Eq)]
pub struct Quote(Arc<str>);

impl Quote {
    pub(crate) fn of(text: &str) -> Option<Self> {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<&str> = text.split('\n').collect();
        for place in 0..lines.len() {
            let has_words_below = lines
                .get(place + 1)
                .is_some_and(|below| !below.trim().is_empty());
            if !has_words_below || lines[place].trim().is_empty() {
                lines[place] = lines[place].trim_end();
            }
        }
        let first = lines.iter().position(|line| !line.is_empty())?;
        let last = lines.iter().rposition(|line| !line.is_empty())?;
        Some(Self(lines[first..=last].join("\n").into()))
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub(crate) fn before(&self, said: &str) -> String {
        let lines = self.0.split('\n').map(|line| match line {
            "" => ">".to_owned(),
            line => format!("> {line}"),
        });
        let quoted = lines.collect::<Vec<_>>().join("\n");
        match said {
            "" => quoted,
            said => format!("{quoted}\n\n{said}"),
        }
    }
}
