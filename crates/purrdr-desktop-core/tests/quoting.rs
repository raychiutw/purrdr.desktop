use crate::support;

use purrdr_desktop_core::{Action, SecretFinding, SecretKind, Typed, Viewer};
use support::Running;
use support::writing::{id, open, opened, outgoing, send, talking, write};

fn quote(running: &mut Running, text: &str) {
    let chat = opened(running);
    running.apply(Action::Quote(chat, Typed::new(text)));
}

fn quoted(running: &Running) -> Option<&str> {
    let quote = running.state().composer().quote.as_ref();
    quote.map(|quote| quote.text())
}

fn prompts(running: &Running) -> Vec<String> {
    running.computer.host.agent().prompts()
}

fn press_send(running: &mut Running) {
    let chat = opened(running);
    running.apply(Action::Send(chat));
}

#[test]
fn a_quote_is_sent_above_the_message_and_then_gone() {
    let mut running = talking();
    write(&mut running, "Does it still work?");
    quote(
        &mut running,
        "I changed the format.\n\nThe layout is the same.",
    );
    assert_eq!(&*running.state().composer().draft, "Does it still work?");
    assert_eq!(
        quoted(&running),
        Some("I changed the format.\n\nThe layout is the same.")
    );

    press_send(&mut running);
    let sent = "> I changed the format.\n>\n> The layout is the same.\n\nDoes it still work?";
    assert_eq!(prompts(&running), [sent]);
    assert_eq!(quoted(&running), None);
    send(&mut running, "Thanks");
    assert_eq!(prompts(&running), [sent, "Thanks"]);
}

#[test]
fn blank_edges_are_not_quoted() {
    let mut running = talking();
    quote(
        &mut running,
        "\r\n  \r\n  first \t\r\n \t\r\nsecond  \rthird  \n\n",
    );
    assert_eq!(quoted(&running), Some("  first\n\nsecond  \nthird"));
    quote(&mut running, " \n\t\n");
    assert_eq!(quoted(&running), Some("  first\n\nsecond  \nthird"));
}

#[test]
fn a_quote_can_be_removed_or_replaced() {
    let mut running = talking();
    quote(&mut running, "First");
    quote(&mut running, "Second");
    assert_eq!(quoted(&running), Some("Second"));
    let chat = opened(&running);
    running.apply(Action::RemoveQuote(chat));
    assert_eq!(quoted(&running), None);
    send(&mut running, "Hello");
    assert_eq!(prompts(&running), ["Hello"]);
}

#[test]
fn each_chat_keeps_its_own_quote() {
    let mut running = talking();
    quote(&mut running, "About refunds");
    open(&mut running, "Release notes");
    assert_eq!(quoted(&running), None);
    send(&mut running, "Hello");
    open(&mut running, "Refund retries");
    assert_eq!(quoted(&running), Some("About refunds"));
    assert_eq!(prompts(&running), ["Hello"]);
}

#[test]
fn a_quote_alone_is_not_sent() {
    let mut running = talking();
    quote(&mut running, "About refunds");
    press_send(&mut running);
    assert!(prompts(&running).is_empty());
    assert_eq!(quoted(&running), Some("About refunds"));
}

#[test]
fn a_secret_in_a_quote_is_noticed_before_sending() {
    let mut running = talking();
    let token = ["gh", "p_", "8fK2mQ9xL4vB7nR1tY6uW3zA5cD0eH2jG8sP"].concat();
    quote(&mut running, &format!("The token\n{token}"));
    send(&mut running, "Is this one still used?");
    assert!(prompts(&running).is_empty());
    let found = running.state().found_secrets().expect("找到了");
    assert_eq!(
        **found,
        [SecretFinding {
            kind: SecretKind::GitHubToken,
            line: 2,
            is_quoted: true,
        }]
    );

    running.apply(Action::SendAnyway(Viewer::Main));
    let sent = format!("> The token\n> {token}\n\nIs this one still used?");
    assert_eq!(prompts(&running), [sent]);
}

#[test]
fn editing_what_was_not_sent_puts_the_quote_back_on_its_own() {
    let mut running = talking();
    running.computer.host.agent().refuses("pane_changed", None);
    quote(&mut running, "About refunds");
    send(&mut running, "Why?");
    let sent = "> About refunds\n\nWhy?";
    assert_eq!(outgoing(&running)[0].0, sent);
    let edit = Action::EditOutgoing(opened(&running), id(&running, sent));
    running.apply(edit);
    assert_eq!(quoted(&running), Some("About refunds"));
    assert_eq!(&*running.state().composer().draft, "Why?");
}

#[test]
fn editing_beside_another_quote_keeps_both() {
    let mut running = talking();
    running.computer.host.agent().refuses("pane_changed", None);
    quote(&mut running, "About refunds");
    send(&mut running, "Why?");
    quote(&mut running, "About notes");
    let edit = Action::EditOutgoing(opened(&running), id(&running, "> About refunds\n\nWhy?"));
    running.apply(edit);
    assert_eq!(quoted(&running), Some("About notes"));
    assert_eq!(
        &*running.state().composer().draft,
        "> About refunds\n\nWhy?"
    );
}

#[test]
fn a_message_with_a_quote_does_not_run_on_the_host() {
    let mut running = talking();
    write(&mut running, "!ls");
    assert!(running.state().composer().runs_on_host);
    quote(&mut running, "About refunds");
    assert!(!running.state().composer().runs_on_host);
}

#[test]
fn nothing_is_quoted_where_nothing_can_be_sent() {
    let running = talking();
    running.computer.host.terminal().is_read_only();
    let mut running = running.reopen();
    assert!(running.state().composer().blocked.is_some());
    quote(&mut running, "About refunds");
    assert_eq!(quoted(&running), None);
}
