use std::fmt;

use purrdr_relay_wire::device_link::parse_device_link;
use purrdr_relay_wire::pairing_wire::{RELAY_KEY_HASH_PARAMETER, parse_pair_link};

const BEGINNINGS: [&str; 2] = ["purrdr://pair?", "purrdr-beta://pair?"];
const SCHEME: &str = "purrdr";
const ENDS_A_SENTENCE: [char; 3] = ['.', ':', '?'];
const CLOSES: &str = "\"'<>)]},」』）";

#[derive(Clone, PartialEq, Eq)]
pub struct PairingLink(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkProblem {
    NotALink,
    SeveralLinks,
}

impl PairingLink {
    pub fn found_in(pasted: &str) -> Result<Self, LinkProblem> {
        let mut links = links_in(pasted);
        if links.is_empty() {
            links = links_in(&pasted.split_whitespace().collect::<String>());
        }
        match (links.pop(), links.is_empty()) {
            (None, _) => Err(LinkProblem::NotALink),
            (Some(link), true) => Ok(Self(link)),
            (Some(_), false) => Err(LinkProblem::SeveralLinks),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for PairingLink {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PairingLink(..)")
    }
}

fn links_in(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    for (start, _) in text.match_indices(SCHEME) {
        let rest = &text[start..];
        if BEGINNINGS
            .iter()
            .any(|beginning| rest.starts_with(beginning))
            && let Some(link) = link_at_the_start(rest)
            && !links.contains(&link)
        {
            links.push(link);
        }
    }
    links
}

fn link_at_the_start(text: &str) -> Option<String> {
    let mut joined = String::new();
    let mut whole = None;
    for (index, line) in text.lines().enumerate() {
        let line = if index == 0 { line } else { line.trim_start() };
        let end = line.find(|letter| !may_be_in_a_link(letter));
        let (part, after) = line.split_at(end.unwrap_or(line.len()));
        let ends_here = !after.trim().is_empty();
        if index > 0 && (part.is_empty() || ends_here && !after.starts_with(|c| CLOSES.contains(c)))
        {
            break;
        }
        joined += part;
        let link = joined.trim_end_matches(ENDS_A_SENTENCE);
        if is_whole(link) {
            whole = Some(link.to_owned());
        }
        if ends_here {
            break;
        }
    }
    whole
}

fn is_whole(link: &str) -> bool {
    let has_a_relay = ["rk", RELAY_KEY_HASH_PARAMETER]
        .iter()
        .any(|name| link.contains(&format!("&{name}=")));
    parse_device_link(link).is_some() && (!has_a_relay || parse_pair_link(link).is_some())
}

fn may_be_in_a_link(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || "-._~:/%&=?[]".contains(letter)
}
