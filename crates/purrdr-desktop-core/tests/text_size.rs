mod support;

use std::fs;

use purrdr_desktop_core::{Action, TextChange, TextSize};
use serde_json::{Value, json};
use support::Running;

fn percent(running: &Running) -> u16 {
    running.state().text_size.percent()
}

fn resize(running: &mut Running, change: TextChange, times: usize) {
    for _ in 0..times {
        running.apply(Action::ResizeText(change));
    }
}

fn kept(running: &Running) -> Value {
    let file = running.computer.settings_file();
    let kept = fs::read(file).expect("設定檔");
    serde_json::from_slice(&kept).expect("JSON")
}

#[test]
fn words_grow_and_shrink_in_steps_up_to_a_limit() {
    let mut running = Running::new();
    assert_eq!(percent(&running), 100);
    assert!(!running.state().text_size.can(TextChange::Default));
    resize(&mut running, TextChange::Larger, 1);
    assert_eq!(percent(&running), 110);
    resize(&mut running, TextChange::Larger, 20);
    assert_eq!(percent(&running), 200);
    assert!(!running.state().text_size.can(TextChange::Larger));
    resize(&mut running, TextChange::Smaller, 20);
    assert_eq!(percent(&running), 80);
    assert!(!running.state().text_size.can(TextChange::Smaller));
    resize(&mut running, TextChange::Default, 1);
    assert_eq!(percent(&running), 100);
}

#[test]
fn the_size_is_still_there_after_reopening() {
    let mut running = Running::new();
    resize(&mut running, TextChange::Larger, 2);
    let mut running = running.reopen();
    assert_eq!(percent(&running), 125);
    resize(&mut running, TextChange::Default, 1);
    assert_eq!(kept(&running).get("conversation_text_size"), None);
}

#[test]
fn settings_without_a_size_or_with_a_strange_one_still_open() {
    for (kept_as, reads) in [
        (Value::Null, 100),
        (json!(113), 110),
        (json!(9000), 200),
        (json!(-5), 80),
        (json!("big"), 100),
    ] {
        let mut running = Running::new();
        resize(&mut running, TextChange::Larger, 1);
        let mut settings = kept(&running);
        match &kept_as {
            Value::Null => {
                let settings = settings.as_object_mut().expect("設定");
                settings.remove("conversation_text_size");
            }
            size => settings["conversation_text_size"] = size.clone(),
        }
        fs::write(running.computer.settings_file(), settings.to_string()).expect("寫入設定檔");
        let running = running.reopen();
        assert_eq!(percent(&running), reads, "{kept_as}");
    }
    assert!(TextSize::default().is_default());
}
