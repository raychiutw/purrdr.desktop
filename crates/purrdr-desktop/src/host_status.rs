use gpui_kit::component::{ActiveTheme as _, Icon, IconName, h_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, div};
use jiff::{Timestamp, ZonedDateTime};
use purrdr_desktop_core::{
    ConnectionKind, Host, HostStatus, HostTrouble, Language, Text, Token, told_moment,
};

use crate::parts::{Words, paragraph, warning};
use crate::{add_ssh, layout, theme};

pub struct Told {
    pub hint: Option<Text>,
    pub help: Text,
    pub troubled: bool,
    pub can_retry: bool,
}

pub fn told(host: &Host) -> Told {
    let told = told_about(host.status);
    if !host.connections.has_others() {
        return told;
    }
    Told {
        help: about_method(host.status),
        ..told
    }
}

pub fn about_herdr(host: &Host) -> Told {
    let status = host.herdr_status();
    if status == host.status {
        told(host)
    } else {
        told_about(status)
    }
}

pub fn why_not(host: &Host, why: HostStatus) -> Text {
    if host.connections.has_others() {
        about_method(why)
    } else {
        told_about(why).help
    }
}

fn about_method(status: HostStatus) -> Text {
    match status {
        HostStatus::Troubled(HostTrouble::DifferentHost | HostTrouble::IdentityChanged) => {
            Text::MethodLeadsElsewhere
        }
        HostStatus::Troubled(HostTrouble::Removed) | HostStatus::CredentialsMissing => {
            Text::MethodNotSignedIn
        }
        status => told_about(status).help,
    }
}

pub fn told_about(status: HostStatus) -> Told {
    let fine = |help| Told {
        hint: None,
        help,
        troubled: false,
        can_retry: false,
    };
    let troubled = |hint, help, can_retry| Told {
        hint: Some(hint),
        help,
        troubled: true,
        can_retry,
    };
    match status {
        HostStatus::Connecting => fine(Text::Connecting),
        HostStatus::Connected => fine(Text::Connected),
        HostStatus::Removing => fine(Text::RemovingHost),
        HostStatus::Reconnecting => Told {
            hint: Some(Text::NameReconnecting),
            ..fine(Text::Reconnecting)
        },
        HostStatus::NotRemoved => Told {
            troubled: true,
            ..fine(Text::HostNotRemoved)
        },
        HostStatus::CredentialsUnreadable => {
            troubled(Text::NameNotSignedIn, Text::CredentialsUnreadable, true)
        }
        HostStatus::CredentialsMissing => {
            troubled(Text::NameNotSignedIn, Text::CredentialsMissing, false)
        }
        HostStatus::Troubled(trouble) => {
            let (hint, help) = explain(trouble);
            troubled(hint, help, true)
        }
    }
}

pub fn help(host: &Host) -> Text {
    match (host.status, host.method_in_use().kind) {
        (HostStatus::Connected, ConnectionKind::Relay) => Text::ConnectedThroughRelay,
        (HostStatus::Connected, ConnectionKind::Https) => Text::ConnectedOverHttps,
        (HostStatus::Connected, ConnectionKind::Ssh) => Text::ConnectedOverSsh,
        (HostStatus::Connected, ConnectionKind::ThisComputer) => Text::ConnectedHere,
        _ => told(host).help,
    }
}

pub fn method(kind: ConnectionKind, words: &Words) -> &'static str {
    kind.name(words.0)
}

fn explain(trouble: HostTrouble) -> (Text, Text) {
    use HostTrouble::*;
    match trouble {
        Offline => (Text::NameOffline, Text::OfflineHelp),
        Unreachable => (Text::NameUnreachable, Text::UnreachableHelp),
        NotTrusted => (Text::NameUnreachable, Text::NotTrustedHelp),
        RelayUnreachable => (Text::NameUnreachable, Text::RelayUnreachableHelp),
        RelayBusy => (Text::NameUnreachable, Text::RelayBusyHelp),
        TooManyDevices => (Text::NameUnreachable, Text::TooManyDevicesHelp),
        Busy => (Text::NameUnreachable, Text::HostBusyHelp),
        NotInstalled => (Text::NameUnreachable, Text::NotInstalledHelp),
        NotRunning => (Text::NameUnreachable, Text::NotRunningHelp),
        Ssh(trouble) => add_ssh::help(trouble),
        Removed => (Text::NameNotSignedIn, Text::RemovedHelp),
        TooOld => (Text::NameNeedsUpdate, Text::TooOldHelp),
        DifferentHost => (Text::NameUnreachable, Text::DifferentHostHelp),
        IdentityChanged => (Text::NameUnreachable, Text::IdentityChangedHelp),
        HerdrMissing => (Text::NameNeedsHerdr, Text::HerdrMissingHelp),
        HerdrStopped => (Text::NameHerdrStopped, Text::HerdrStoppedHelp),
        HerdrFailed => (Text::NameHerdrFailed, Text::HerdrFailedHelp),
        Unknown => (Text::NameUnreachable, Text::UnknownTroubleHelp),
    }
}

pub struct Brief {
    pub text: String,
    is_connected: bool,
    is_troubled: bool,
}

impl Brief {
    pub fn element(self, cx: &App) -> Div {
        let told = if self.is_troubled {
            warning(&self.text, cx).into_any_element()
        } else {
            paragraph(&self.text).into_any_element()
        };
        let mark = if self.is_troubled {
            Some(trouble_mark(cx).into_any_element())
        } else {
            let color = theme::color(Token::AccentText, cx);
            let dot = div().flex_none().size(layout::STATUS_DOT).rounded_full();
            self.is_connected.then(|| dot.bg(color).into_any_element())
        };
        h_flex()
            .min_w_0()
            .gap(layout::TAG_GAP)
            .children(mark)
            .child(div().min_w_0().child(told))
    }
}

pub fn trouble_mark(cx: &App) -> Icon {
    Icon::new(IconName::TriangleAlert)
        .size(layout::TROUBLE_MARK)
        .flex_none()
        .text_color(cx.theme().danger)
}

pub fn in_brief(host: &Host, words: &Words) -> Brief {
    let told = told(host);
    let is_connected = host.status == HostStatus::Connected;
    let text = match (is_connected && host.read_only, told.hint) {
        _ if host.no_tool_works() => Text::NoWorkingTool,
        (true, _) => Text::ConnectedReadOnly,
        (false, Some(hint)) if told.troubled => brief_trouble(host.status, hint),
        _ => help(host),
    };
    Brief {
        text: words.get(text).to_owned(),
        is_connected,
        is_troubled: told.troubled,
    }
}

pub fn on_its_page(host: &Host, now: &ZonedDateTime, words: &Words) -> Brief {
    let brief = in_brief(host, words);
    if brief.is_connected {
        let text = words.get(help(host)).to_owned();
        return Brief { text, ..brief };
    }
    let last = host.last_connected.filter(|_| !host.is_reached);
    let Some(last) = last.filter(|_| told(host).hint.is_some() && brief.is_troubled) else {
        return brief;
    };
    let time = moment_in_a_sentence(last, now, words);
    let text = words.get(Text::LastConnected);
    let text = text
        .replace("{status}", &brief.text)
        .replace("{time}", &time);
    Brief { text, ..brief }
}

pub fn moment_in_a_sentence(at: Timestamp, now: &ZonedDateTime, words: &Words) -> String {
    let time = told_moment(at, now, words.0);
    match words.0 {
        Language::English => within_a_sentence(&time),
        Language::TraditionalChinese => time,
    }
}

fn within_a_sentence(time: &str) -> String {
    time.replace("Today", "today")
        .replace("Yesterday", "yesterday")
}

fn brief_trouble(status: HostStatus, hint: Text) -> Text {
    if matches!(
        status,
        HostStatus::Troubled(HostTrouble::DifferentHost | HostTrouble::IdentityChanged)
    ) {
        return Text::AnotherHostAnswered;
    }
    match hint {
        Text::NameNotSignedIn => Text::HostNotSignedIn,
        Text::NameNeedsUpdate => Text::HostNeedsUpdate,
        Text::NameNeedsHerdr => Text::NoHerdr,
        Text::NameHerdrStopped => Text::HerdrNotRunning,
        Text::NameHerdrFailed => Text::HerdrNotResponding,
        Text::NameOffline => Text::HostIsOffline,
        _ => Text::HostIsUnreachable,
    }
}
