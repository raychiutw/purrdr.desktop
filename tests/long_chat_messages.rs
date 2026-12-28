use std::collections::BTreeSet;

use purrdr_desktop_validation::long_chat_messages::{INITIAL_COUNT, message};

#[test]
fn the_conversation_is_the_same_on_every_run_and_computer() {
    let digest = (0..INITIAL_COUNT + 1_000).fold(0xcbf2_9ce4_8422_2325_u64, |digest, index| {
        let message = message(index);
        message
            .author
            .bytes()
            .chain(message.markdown.bytes())
            .fold(digest, |digest, byte| {
                (digest ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
            })
    });
    assert_eq!(format!("{digest:016x}"), "da62dd5dcd503708");
}

#[test]
fn ten_thousand_messages_mix_long_text_tables_and_code() {
    assert_eq!(INITIAL_COUNT, 10_000);
    let messages: Vec<_> = (0..INITIAL_COUNT).map(message).collect();
    let count = |matches: fn(&str) -> bool| {
        messages
            .iter()
            .filter(|message| matches(&message.markdown))
            .count()
    };

    assert!(count(|text| text.contains("| --- |")) >= 1_000);
    assert!(count(|text| text.contains("```rust")) >= 1_000);
    assert!(count(|text| text.chars().count() >= 400 && !text.contains("```")) >= 1_000);
    assert!(count(|text| text.len() > 4 * 1024) >= 50);
    assert!(count(|text| text.chars().count() < 60) >= 1_000);

    let different: BTreeSet<_> = messages.iter().map(|message| &message.markdown).collect();
    assert_eq!(different.len(), INITIAL_COUNT);
}
