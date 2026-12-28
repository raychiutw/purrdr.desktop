use purrdr_desktop_core::{LinkProblem, PairingLink};
use purrdr_desktop_testing::{Certificate, Computer, FakeHost};

fn host_with_every_way() -> FakeHost {
    let host = Computer::new().host;
    host.answers_at("https://192.0.2.20:47821", Certificate::SelfSigned);
    host.answers_at("https://studio.example", Certificate::Trusted);
    host
}

fn found(pasted: &str) -> Result<String, LinkProblem> {
    PairingLink::found_in(pasted).map(|link| link.as_str().to_owned())
}

fn wrapped(text: &str, width: usize, line_end: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let lines = letters.chunks(width).map(String::from_iter);
    lines.collect::<Vec<_>>().join(line_end)
}

#[test]
fn the_link_is_found_among_what_the_host_shows_around_it() {
    let link = host_with_every_way().link();
    let screen = format!(
        "On the computer you want to add, open Purrdr, add a host, and paste this whole link:\n\n{link}\n\nIf you cannot copy it, type these instead:\n  Address:      https://192.0.2.20:47821\n  Pairing code: K7QM-2XPA  (full access; single use, expires in 10 minutes)\n"
    );
    for pasted in [
        link.clone(),
        screen.clone(),
        screen.replace('\n', " "),
        format!("  Link:         {link}\n"),
        format!("\t「{link}」。"),
        format!("<a href=\"{link}\">"),
        format!("({link})."),
        format!("{link}\n{link}"),
        format!("{link}\nstudio% "),
        format!("{link}\nray@studio ~ %"),
    ] {
        assert_eq!(found(&pasted).as_deref(), Ok(link.as_str()), "{pasted}");
    }
}

#[test]
fn a_link_the_terminal_broke_over_lines_is_put_back_together() {
    let host = host_with_every_way();
    for link in [host.link(), host.link_without_a_relay()] {
        for width in [40, 80, 81, 132] {
            for line_end in ["\n", "\r\n", "  \n", "\n  "] {
                let broken = wrapped(&link, width, line_end);
                let pasted =
                    format!("paste this whole link:\n\n{broken}\n\n  Pairing code: K7QM-2XPA\n");
                assert_eq!(found(&pasted).as_deref(), Ok(link.as_str()), "{width}");
            }
        }
        let (start, end) = link.split_at(9);
        assert_eq!(
            found(&format!("{start}\n{end}")).as_deref(),
            Ok(link.as_str())
        );
    }
    let link = host.link();
    let broken = wrapped(&link, 80, " ");
    assert_eq!(found(&broken).as_deref(), Ok(link.as_str()));
}

#[test]
fn a_link_for_the_test_version_works_too() {
    let link = host_with_every_way()
        .link()
        .replace("purrdr:", "purrdr-beta:");
    let pasted = format!("Link: {link}\n");
    assert_eq!(found(&pasted).as_deref(), Ok(link.as_str()));
}

#[test]
fn nothing_usable_and_more_than_one_are_told_apart() {
    let host = host_with_every_way();
    let link = host.link();
    let another = link.replace("K7QM-2XPA", "9TRW-4LCD");
    let cut = &link[..120];
    assert_eq!(found(""), Err(LinkProblem::NotALink));
    assert_eq!(found("https://example.com"), Err(LinkProblem::NotALink));
    assert_eq!(found(cut), Err(LinkProblem::NotALink));
    let both = format!("{link}\n\n{another}");
    assert_eq!(found(&both), Err(LinkProblem::SeveralLinks));
    let both = format!("{link} {another}");
    assert_eq!(found(&both), Err(LinkProblem::SeveralLinks));
    let one_is_cut = format!("{cut}\n\n{another}");
    assert_eq!(found(&one_is_cut), Ok(another));
}
