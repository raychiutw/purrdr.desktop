use crate::support;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{ScrollDelta, TestAppContext, point};
use purrdr_desktop_testing::{Computer, Error, HostKey};
use support::{ADD_HOST, Screen, add_host, open_host_page, open_hosts_page, type_text};

const STUDIO: &str = "me@studio.example -p 2222";

fn reachable() -> Computer {
    let computer = Computer::new();
    computer.host.identifies_as("studio");
    computer.ssh().leads_to(STUDIO, &computer.host);
    computer
}

fn join(screen: &mut Screen, typed: &str) {
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "use-ssh");
    type_text(screen, typed);
    screen.press("enter");
}

#[gpui_kit::test]
fn a_host_is_added_over_ssh(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    screen.computer.ssh().answers(false);
    join(&mut screen, STUDIO);
    assert!(screen.shows(main, "Connecting to the Host…"));
    assert!(!screen.shows(main, "Keep that screen open on the host."));
    screen.computer.ssh().answers(true);
    screen.settle();
    assert!(screen.shows(main, "Host Added"));
    screen.click(main, "show-chats");
    screen.resize(1080.);
    let settings = open_hosts_page(&mut screen);
    assert!(screen.shows(settings, "Connected · Over SSH"));
}

#[gpui_kit::test]
fn a_new_host_key_is_compared_before_signing_in(cx: &mut TestAppContext) {
    let computer = reachable();
    computer.ssh().host_key_is(HostKey::New);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    join(&mut screen, STUDIO);
    assert!(screen.shows(main, "Is This Your Host?"));
    assert!(screen.shows(
        main,
        "This computer hasn’t connected to me@studio.example -p 2222 with SSH before, so please compare. Purrdr hasn’t signed in yet."
    ));
    assert!(screen.shows(main, "ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub"));
    assert!(screen.shows(
        main,
        r"ssh-keygen -lf $env:ProgramData\ssh\ssh_host_ed25519_key.pub"
    ));
    let unix = screen.find(main, "unix-host-key");
    assert_eq!(unix.label(), Some("Copy the command for macOS or Linux"));
    let windows = screen.find(main, "windows-host-key");
    let name = "Copy the command for Windows (PowerShell)";
    assert_eq!(windows.label(), Some(name));
    let fingerprint = screen.computer.ssh().fingerprint();
    let shown = format!("SSH fingerprint (ED25519): {fingerprint}");
    assert!(screen.shows(main, &shown));
    screen.press("enter");
    screen.press("space");
    assert!(screen.computer.ssh().trusted().is_empty());
    assert_eq!(screen.computer.ssh().times_signed_in(), 0);

    screen.step(main, |window, cx| {
        let down = ScrollDelta::Lines(point(0., -40.));
        window.scroll("windows-host-key", down, cx);
    });
    assert!(screen.looks_the_same(main, "confirm-fingerprint", "cancel-adding-host"));
    screen.click(main, "confirm-fingerprint");
    assert!(screen.shows(main, "Host Added"));
    assert_eq!(screen.computer.ssh().trusted(), [fingerprint]);
}

#[gpui_kit::test]
fn a_changed_host_key_cannot_be_skipped(cx: &mut TestAppContext) {
    let computer = reachable();
    computer.ssh().host_key_is(HostKey::Changed);
    let mut screen = Screen::open_on(computer, cx);
    let main = screen.main;
    join(&mut screen, STUDIO);
    assert!(screen.shows(main, "The Host’s Fingerprint Has Changed"));
    assert!(!screen.shows(main, "It Matches, Continue"));
    assert!(screen.looks_the_same(main, "try-ssh-again", "cancel-adding-host"));
    screen.click(main, "try-ssh-again");
    let typed = screen.find(main, "ssh-destination");
    assert_eq!(typed.value(), Some(STUDIO));
    screen.press("enter");
    assert!(screen.shows(main, "The Host’s Fingerprint Has Changed"));
    assert_eq!(screen.computer.ssh().times_signed_in(), 0);
}

#[gpui_kit::test]
fn every_failure_has_its_own_explanation(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    for (refusal, title, command) in [
        (
            Error::SshNotInstalled,
            "This Computer Doesn’t Have SSH",
            None,
        ),
        (Error::SshUnreachable, "Can’t Reach the Host with SSH", None),
        (
            Error::SshPasswordRequired,
            "SSH Couldn’t Sign In Without a Password",
            None,
        ),
        (
            Error::SshKeyRefused,
            "SSH Couldn’t Sign In with Your Keys",
            None,
        ),
        (
            Error::TailscaleSignInRequired,
            "Sign In to Tailscale First",
            None,
        ),
        (
            Error::TailscaleNotAllowed,
            "Tailscale Doesn’t Allow SSH to This Host",
            None,
        ),
        (
            Error::HostNotInstalled,
            "The Host Service Isn’t Installed There",
            None,
        ),
        (
            Error::HostNotRunning,
            "The Host Service Isn’t Running",
            Some("purrdr install --yes"),
        ),
        (
            Error::HostTooOld,
            "Purrdr on the Host Needs an Update",
            Some("purrdr update"),
        ),
        (Error::ConnectionFailed, "The Host Couldn’t Be Added", None),
    ] {
        screen.computer.ssh().refuses(refusal);
        join(&mut screen, STUDIO);
        assert!(screen.shows(main, title), "{title}");
        for line in ["purrdr install --yes", "purrdr update"] {
            assert_eq!(screen.shows(main, line), command == Some(line), "{title}");
        }
        assert!(!screen.shows(main, "Paste a New Link"));
        assert!(!screen.looks_the_same(main, "try-ssh-again", "cancel-adding-host"));
        screen.click(main, "cancel-adding-host");
    }
}

#[gpui_kit::test]
fn something_ssh_cannot_use_is_explained_and_stays_in_the_field(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    screen.press(ADD_HOST);
    screen.click(main, "use-ssh");
    assert_eq!(screen.find(main, "join-over-ssh").disabled(), Some(true));
    type_text(&mut screen, "-v studio");
    screen.press("enter");
    assert!(screen.shows(
        main,
        "Purrdr can’t use this. Enter only a name or user@host. You can add -p and a port number. Put any other options in your SSH settings."
    ));
    let typed = screen.find(main, "ssh-destination");
    assert_eq!(typed.value(), Some("-v studio"));
    screen.click(main, "back-to-link");
    assert!(screen.shows(main, "Other ways to add a host:"));
}

#[gpui_kit::test]
fn the_same_host_over_ssh_is_asked_about(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    add_host(&mut screen, "Studio Mac");
    join(&mut screen, STUDIO);
    assert!(screen.shows(
        main,
        "This is the same host as Studio Mac. Add SSH as another way to connect to it? Its name, pinned chats, and current connection stay the same."
    ));
    screen.click(main, "add-connection-method");
    assert!(screen.shows(main, "Connection Added"));
}

#[gpui_kit::test]
fn a_host_key_that_stays_is_told_until_it_is_put_away(cx: &mut TestAppContext) {
    let mut screen = Screen::open_on(reachable(), cx);
    let main = screen.main;
    join(&mut screen, STUDIO);
    screen.click(main, "show-chats");
    screen.computer.ssh().cannot_forget(Error::LocalFile);
    let settings = open_host_page(&mut screen);
    screen.click(settings, "remove-host");
    screen.answer(settings, true);
    assert!(screen.shows(settings, "No hosts yet."));
    let told = "This computer may still have the SSH host key record for me@studio.example -p 2222. To delete it, open ssh_known_hosts in Purrdr’s settings folder and remove the matching line.";
    assert!(screen.shows(settings, told));
    screen.click(settings, "dismiss-host-keys-left");
    assert!(!screen.shows(settings, told));
}
