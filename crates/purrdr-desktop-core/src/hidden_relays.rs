use std::collections::HashSet;

use reqwest::Url;
use serde::Serialize;
use sha2::{Digest, Sha256};

const MARK_LENGTH: usize = 64;

#[derive(Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct HiddenRelays(Vec<String>);

impl HiddenRelays {
    pub fn restored(kept: Vec<String>) -> Self {
        Self(kept.into_iter().filter(|kept| is_mark(kept)).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn has(&self, address: &str) -> bool {
        !self.is_empty() && self.0.contains(&mark(address))
    }

    pub fn hide(&mut self, address: &str) {
        if !self.has(address) {
            self.0.push(mark(address));
        }
    }

    pub fn show(&mut self, address: &str) {
        let shown = mark(address);
        self.0.retain(|hidden| *hidden != shown);
    }

    pub fn keep_only<'a>(&mut self, used: impl Iterator<Item = &'a str>) {
        if self.is_empty() {
            return;
        }
        let used: HashSet<_> = used.map(mark).collect();
        self.0.retain(|hidden| used.contains(hidden));
    }
}

fn is_mark(kept: &str) -> bool {
    let is_hex = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    kept.len() == MARK_LENGTH && kept.bytes().all(is_hex)
}

fn mark(address: &str) -> String {
    let address = address.trim();
    let tidy = Url::parse(address).map_or_else(|_| address.to_owned(), String::from);
    let digest = Sha256::digest(tidy.trim_end_matches('/'));
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELAY: &str = "https://relay.example";
    const MARK: &str = "5b1ee9f74124d862a80043dd2cd0dff5528c3ed029233b16dbceac324fecaef5";

    #[test]
    fn a_relay_keeps_the_same_mark_in_every_version() {
        assert_eq!(mark(RELAY), MARK);
    }

    #[test]
    fn the_same_relay_written_another_way_is_hidden_too() {
        let mut hidden = HiddenRelays::default();
        hidden.hide(RELAY);
        assert!(hidden.has("https://relay.example/"));
        assert!(hidden.has("HTTPS://Relay.Example:443"));
        assert!(!hidden.has("https://other.example"));
        hidden.show("https://relay.example/");
        assert!(hidden.is_empty());
    }

    #[test]
    fn only_marks_are_restored() {
        let kept = vec![RELAY.to_owned(), MARK.to_owned()];
        let hidden = HiddenRelays::restored(kept);
        assert!(hidden.0 == [MARK]);
    }
}
