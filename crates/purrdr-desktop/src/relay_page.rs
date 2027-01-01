use gpui_kit::base::RadioGroup;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::Radio;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, Context, Div, Entity, Role, SharedString, Subscription, Window, div,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use purrdr_desktop_core::{
    CLOUDFLARE_TOKEN_PAGE, Desktop, Host, HostId, NotOnRelay, RELAY_SETUP_COMMAND, RelayAccount,
    RelayAct, RelayOnHost, RelayOnHostStage, RelayPage, RelayService, RelaySetup, RelaySetupStage,
    RelayStep, RelayTrouble, SettingsPage, State, Text, Token, Typed, relay_service_version,
    told_whole_date,
};

use crate::add_host::step;
use crate::controls::{ButtonLook as _, row_button};
use crate::host_status::{in_brief, method};
use crate::menu::{Choice, Menu, opens_menu};
use crate::parts::{
    Command, Copies, UPDATE, Words, card, heading, labelled, note, paragraph, set_apart,
    small_note, text_button,
};
use crate::relay_rows::{act, renew, shown_address, token_notice, told_standing};
use crate::relay_upkeep::{latest, maintenance, news};
use crate::setup_code::{self, OnClipboard};
use crate::system::{System, habits, running};
use crate::system_panels::Question;
use crate::upkeep_parts::{Mark, fact, group, outcome, steps};
use crate::{app, commands, host_icon, layout, theme, web_pages};

const HIDDEN_CODE: &str = "purrdr-relay-v1:••••••••••••••••••••";

pub struct RelayView {
    desktop: Entity<Desktop>,
    typing: Option<Typing>,
    account: Option<String>,
    revealed: Option<String>,
}

struct Typing {
    token: Entity<InputState>,
    _typed: Subscription,
}

pub fn shown(state: &State) -> Option<&RelayPage> {
    let is_shown = state.settings_page == SettingsPage::Hosts;
    state.relay_page.as_ref().filter(|_| is_shown)
}

fn service<'a>(state: &'a State, address: &str) -> Option<&'a RelayService> {
    state
        .relays
        .iter()
        .find(|service| service.address == address)
}

fn host_named(state: &State, id: &HostId) -> String {
    let host = state.hosts.iter().find(|host| host.id == *id);
    host.map(|host| host.name.clone()).unwrap_or_default()
}

fn name_of_setup(setup: &RelaySetup, state: &State) -> Text {
    match &setup.renews {
        None => Text::SetUpRelay,
        Some(address) => {
            let has_token = service(state, address).is_some_and(|it| it.token.is_some());
            if has_token {
                Text::RenewToken
            } else {
                Text::AddToken
            }
        }
    }
}

pub fn title(page: &RelayPage, state: &State, words: &Words) -> String {
    match page {
        RelayPage::Service(_) => words.get(Text::RelayServiceTitle).to_owned(),
        RelayPage::SetUp(setup) => words.get(name_of_setup(setup, state)).to_owned(),
        RelayPage::OnHost(on_host) => match &on_host.host {
            Some(host) => words.about(Text::RelayOnHost, &host_named(state, host)),
            None => words.get(Text::RelayOnNewHost).to_owned(),
        },
    }
}

pub fn back(page: &RelayPage) -> Text {
    match page {
        RelayPage::Service(_) => Text::BackToHosts,
        RelayPage::SetUp(_) | RelayPage::OnHost(_) => Text::Back,
    }
}

pub fn drops_code(page: Option<&RelayPage>) -> bool {
    matches!(page, Some(RelayPage::OnHost(on_host)) if on_host.is_unfinished())
}

pub fn leaving(
    page: Option<&RelayPage>,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
    leave: impl Fn(&mut App) + Clone + 'static,
) {
    if !drops_code(page) {
        return leave(cx);
    }
    Question::new(
        words.get(Text::AskToLeaveCode),
        words.get(Text::LeavingDropsCode),
        words.get(Text::Leave),
    )
    .or(words.get(Text::StayHere))
    .ask(window, cx, move |_, cx| leave(cx));
}

fn open_token_page(id: &'static str, label: Text, words: &Words, cx: &App) -> Button {
    Button::new(id)
        .plain(cx)
        .label(words.get(label))
        .on_click(|_, _, cx| web_pages::open(CLOUDFLARE_TOKEN_PAGE, cx))
}

fn add_host(words: &Words, cx: &App) -> Button {
    Button::new("add-host-from-relay")
        .plain(cx)
        .label(words.asking(Text::AddHostEllipsis, cx))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(commands::AddHost), cx))
}

fn go_back(id: &'static str, label: Text, words: &Words) -> Button {
    Button::new(id)
        .label(words.get(label))
        .on_click(|_, _, cx| act(RelayAct::GoBack, cx))
}

fn buttons(shown: impl IntoIterator<Item = Button>) -> Div {
    h_flex()
        .w_full()
        .justify_end()
        .gap(layout::GAP)
        .children(shown)
}

fn explain(trouble: RelayTrouble) -> (Text, Text) {
    use RelayTrouble::*;
    match trouble {
        TokenRejected => (Text::TokenNotAccepted, Text::CreateNewTokenNext),
        TokenInactive => (Text::TokenExpiredOrOff, Text::CreateNewTokenNext),
        NoPermission => (Text::TokenCannotSetUpRelay, Text::CreateRightTokenNext),
        NoAccount => (Text::TokenSeesNoAccount, Text::CreateRightTokenNext),
        OtherRelay => (Text::TokenSeesOtherRelay, Text::UseTheSameAccountNext),
        Unreachable => (Text::CannotReachCloudflare, Text::CheckInternetNext),
        Unsettled => (Text::RelayUnsettled, Text::RelayUnsettledNext),
        Refused => (Text::CloudflareRefused, Text::CloudflareRefusedNext),
        TokenNotSaved => (Text::TokenNotSaved, Text::NotSavedHereNext),
    }
}

fn token_storage(cx: &App) -> (Text, Text) {
    match running(cx) {
        System::Mac => (Text::TokenKeptOnMac, Text::KeptInKeychain),
        System::Windows => (Text::TokenKeptOnWindows, Text::KeptInCredentialManager),
        System::Linux => (Text::TokenKeptOnLinux, Text::KeptInPasswordStorage),
    }
}

fn date(at: Timestamp, words: &Words) -> String {
    told_whole_date(at.to_zoned_datetime(TimeZone::system()).date(), words.0)
}

fn version_told(service: &RelayService, words: &Words) -> String {
    let version = match &service.version {
        Some(version) => version.as_str(),
        None => words.get(Text::RelayVersionUnknown),
    };
    match told_standing(service.standing) {
        Some(standing) => format!("{version} · {}", words.get(standing)),
        None => version.to_owned(),
    }
}

fn host_row(host: &Host, told: &str, end: Option<Button>, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(host_icon::badge(host.icon, layout::SMALL_HOST_ICON, cx))
        .child(
            labelled(
                host.name.clone(),
                Role::Label,
                format!("{}, {told}", host.name).into(),
            )
            .flex_1()
            .min_w_0()
            .child(host.name.clone())
            .child(small_note(told, cx)),
        )
        .children(end.map(Button::flex_none))
        .into_any_element()
}

fn why_not(host: &Host, words: &Words) -> Option<&'static str> {
    let why_not = match (host.is_reached, host.read_only) {
        (false, _) => Text::OfflineConnectFirst,
        (true, true) => Text::OnlyWatching,
        (true, false) => return None,
    };
    Some(words.get(why_not))
}

fn let_another_use(service: &RelayService, state: &State, words: &Words, cx: &App) -> AnyElement {
    let others = state.hosts.iter();
    let others = others.filter(|host| !service.hosts.contains(&host.id));
    let others: Vec<_> = others
        .map(|host| (host.id.clone(), host.name.clone(), why_not(host, words)))
        .collect();
    let new_host = words.asking(Text::AddHostEllipsis, cx);
    let menu = move |_: &mut Window, _: &mut App| {
        let menu = others
            .iter()
            .fold(Menu::new(), |menu, (id, name, why_not)| {
                let id = id.clone();
                let choice = Choice::new(name.clone()).disabled(why_not.is_some());
                let choice = match why_not {
                    Some(why_not) => choice.detail(*why_not),
                    None => choice,
                };
                menu.choice(
                    choice.on_choose(move |_, cx| act(RelayAct::LetUse(Some(id.clone())), cx)),
                )
            });
        let menu = if others.is_empty() {
            menu
        } else {
            menu.separator()
        };
        menu.choice(
            Choice::new(new_host.clone()).on_choose(|_, cx| act(RelayAct::LetUse(None), cx)),
        )
    };
    let button = text_button(
        "let-another-host-use",
        theme::color(Token::AccentText, cx),
        cx,
    )
    .label(words.asking(Text::LetAnotherHostUse, cx));
    opens_menu(button, Anchor::BottomLeft, menu, cx)
}

fn hosts_that_use(service: &RelayService, state: &State, words: &Words, cx: &App) -> Div {
    let using = state.hosts.iter();
    let using = using.filter(|host| service.hosts.contains(&host.id));
    let rows = using.map(|host| {
        let kind = host.method_in_use().kind;
        let told = match host.method_in_use().relay.as_deref() == Some(&service.address) {
            true => words.get(Text::RelayInUseNow).to_owned(),
            false => words
                .get(Text::RelayIsBackup)
                .replace("{method}", method(kind, words)),
        };
        host_row(host, &told, None, cx)
    });
    let another = let_another_use(service, state, words, cx);
    v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(
            words.get(Text::HostsThatUseRelay),
            layout::BODY_TEXT,
        ))
        .child(group(rows.chain([another]), cx))
}

fn delete_token(address: &str, words: &Words, cx: &App) -> Button {
    let (address, words) = (address.to_owned(), *words);
    row_button("delete-token", cx)
        .label(words.asking(Text::DeleteTokenEllipsis, cx))
        .on_click(move |_, window, cx| {
            let address = address.clone();
            Question::new(
                words.get(Text::AskToDeleteToken),
                words.get(Text::WhatDeletingTokenDoes),
                words.get(Text::Delete),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask(window, cx, move |_, cx| {
                act(RelayAct::DeleteToken(address.clone()), cx);
            });
        })
}

fn token_section(service: &RelayService, words: &Words, cx: &App) -> Div {
    let section = v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(heading(words.get(Text::CloudflareToken), layout::BODY_TEXT));
    let address = service.address.clone();
    let Some(token) = &service.token else {
        let add = row_button("add-token", cx)
            .label(words.asking(Text::AddTokenEllipsis, cx))
            .on_click(move |_, _, cx| act(RelayAct::RenewToken(address.clone()), cx));
        let not_here = words.get(Text::TokenNotHere);
        let row = fact(Text::CloudflareToken, not_here, Some(add), words, cx);
        let row = group([row.into_any_element()], cx);
        return section
            .child(set_apart("token-not-here", row))
            .child(note(words.get(Text::WhatTokenIsFor), cx));
    };
    let expires = match token.expires_at {
        Some(at) => date(at, words),
        None => words.get(Text::TokenNeverExpires).to_owned(),
    };
    let new = renew("renew-token", &service.address, words, cx).small();
    let (_, kept_in) = token_storage(cx);
    let delete = delete_token(&service.address, words, cx);
    let rows = [
        fact(Text::TokenExpires, &expires, Some(new), words, cx).into_any_element(),
        fact(
            Text::TokenKeptIn,
            words.get(kept_in),
            Some(delete),
            words,
            cx,
        )
        .into_any_element(),
    ];
    section
        .child(group(rows, cx))
        .when(service.token_not_deleted, |section| {
            let again = Button::new("delete-token-again")
                .plain(cx)
                .label(words.get(Text::TryAgain))
                .on_click(move |_, _, cx| act(RelayAct::DeleteTokenAgain(address.clone()), cx));
            let title = words.get(Text::TokenNotDeleted);
            section.child(outcome(Mark::Trouble, title, None, Some(again), cx))
        })
}

fn service_page(service: &RelayService, state: &State, words: &Words, cx: &App) -> Div {
    let address = shown_address(&service.address);
    let version = version_told(service, words);
    let rows = [
        fact(Text::RelayAddress, address, None, words, cx),
        fact(Text::Version, &version, None, words, cx),
    ];
    let rows = rows.into_iter().chain(latest(service, state, words, cx));
    page()
        .children(news(service, state, words, cx))
        .children(token_notice(0, service, words, cx))
        .child(group(rows.map(Div::into_any_element), cx))
        .child(hosts_that_use(service, state, words, cx))
        .child(token_section(service, words, cx))
        .child(maintenance(service, state, words, cx))
}

fn page() -> Div {
    v_flex().w_full().gap(layout::GUIDE_GAP)
}

fn permissions(words: &Words, cx: &App) -> Div {
    let accent = theme::color(Token::AccentText, cx);
    let needed = [
        ("Workers Scripts: Edit", Text::WorkersScriptsEditDoes),
        ("Account Settings: Read", Text::AccountSettingsReadDoes),
    ];
    let rows = needed.map(|(name, does)| {
        let does = words.get(does);
        h_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                Icon::new(IconName::Check)
                    .small()
                    .flex_none()
                    .text_color(accent),
            )
            .child(
                labelled(name, Role::ListItem, format!("{name}, {does}").into())
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(small_note(does, cx)),
            )
            .into_any_element()
    });
    v_flex()
        .w_full()
        .items_start()
        .gap(layout::GAP)
        .child(group(rows, cx))
        .child(
            h_flex()
                .gap(layout::WIDE_GAP)
                .child(open_token_page(
                    "create-token",
                    Text::CreateTokenInBrowser,
                    words,
                    cx,
                ))
                .child(small_note(words.get(Text::PermissionsFilledIn), cx)),
        )
}

fn step_name(step: RelayStep) -> Text {
    match step {
        RelayStep::CheckToken => Text::CheckTheToken,
        RelayStep::FindAccount => Text::FindCloudflareAccount,
        RelayStep::PrepareAddress => Text::PrepareRelayAddress,
        RelayStep::SetUp => Text::SetUpTheRelay,
        RelayStep::TurnOn => Text::TurnRelayOn,
    }
}

fn working(step: RelayStep, renews: bool, words: &Words, cx: &App) -> Div {
    if renews {
        let title = words.get(Text::CheckingTokenEllipsis);
        return page()
            .child(outcome(Mark::Busy, title, None, None, cx))
            .child(buttons([go_back(
                "cancel-relay-setup",
                Text::Cancel,
                words,
            )
            .plain(cx)]));
    }
    let all = [
        RelayStep::CheckToken,
        RelayStep::FindAccount,
        RelayStep::PrepareAddress,
        RelayStep::SetUp,
        RelayStep::TurnOn,
    ];
    let named = all.map(|step| (step, step_name(step)));
    page()
        .child(heading(
            words.get(Text::SettingUpRelay),
            layout::WELCOME_TEXT,
        ))
        .child(card(cx).child(steps(Text::SetUpRelay, named, step, words, cx)))
        .child(note(words.get(Text::RelaySafeToInterrupt), cx))
        .child(buttons([go_back(
            "cancel-relay-setup",
            Text::Cancel,
            words,
        )
        .plain(cx)]))
}

fn looking(words: &Words, cx: &App) -> Div {
    let title = words.get(Text::LookingAtRelay);
    let told = words.get(Text::DoneStepsNotRepeated);
    page()
        .child(outcome(Mark::Busy, title, Some(told), None, cx))
        .child(buttons([go_back(
            "cancel-relay-setup",
            Text::Cancel,
            words,
        )
        .plain(cx)]))
}

fn failed(trouble: RelayTrouble, words: &Words, cx: &App) -> Div {
    let (title, next) = explain(trouble);
    let again = Button::new("try-relay-setup-again")
        .plain(cx)
        .label(words.get(Text::TryAgain))
        .on_click(|_, _, cx| act(RelayAct::TryAgain, cx));
    let (title, next) = (words.get(title), words.get(next));
    page()
        .child(outcome(Mark::Trouble, title, Some(next), Some(again), cx))
        .child(buttons([go_back(
            "cancel-relay-setup",
            Text::Cancel,
            words,
        )
        .plain(cx)]))
}

fn found_relay(service: Option<&RelayService>, version: &str, words: &Words, cx: &App) -> Div {
    let is_current = version == relay_service_version();
    let told = match (is_current, service) {
        (true, _) => words.get(Text::NothingNewCreated).to_owned(),
        (false, Some(service)) => {
            let version = words.get(Text::RelayVersionIs);
            version.replace("{version}", &version_told(service, words))
        }
        (false, None) => words.get(Text::RelayVersionIs).to_owned(),
    };
    let told = told.replace("{version}", version);
    let title = words.get(Text::FoundExistingRelay);
    outcome(Mark::Good, title, Some(&told), None, cx)
}

fn ready(address: &str, found: Option<&str>, state: &State, words: &Words, cx: &App) -> Div {
    let service = service(state, address);
    let hosts = state.hosts.iter().enumerate().map(|(place, host)| {
        let uses = service.is_some_and(|service| service.hosts.contains(&host.id));
        let why_not = why_not(host, words);
        let told = match (uses, why_not) {
            (true, _) => words.get(Text::AlreadyUsesRelay).to_owned(),
            (false, Some(why_not)) => why_not.to_owned(),
            (false, None) => in_brief(host, words).text,
        };
        let id = host.id.clone();
        let use_it = Button::new(("let-host-use", place))
            .plain(cx)
            .small()
            .label(words.asking(Text::UseEllipsis, cx))
            .accessibility_label(words.about(Text::LetHostUseRelay, &host.name))
            .disabled(why_not.is_some())
            .on_click(move |_, _, cx| act(RelayAct::LetUse(Some(id.clone())), cx));
        host_row(host, &told, (!uses).then_some(use_it), cx)
    });
    let top = match found {
        Some(version) => found_relay(service, version, words, cx).into_any_element(),
        None => v_flex()
            .w_full()
            .items_center()
            .gap(layout::GAP)
            .child(
                Icon::new(IconName::CircleCheck)
                    .size(layout::BIG_HOST_ICON)
                    .text_color(theme::color(Token::AccentText, cx)),
            )
            .child(heading(words.get(Text::RelayIsReady), layout::WELCOME_TEXT))
            .into_any_element(),
    };
    let new_host = Button::new("let-new-host-use")
        .plain(cx)
        .label(words.asking(Text::AddHostEllipsis, cx))
        .on_click(|_, _, cx| act(RelayAct::LetUse(None), cx));
    let done = Button::new("finish-relay-setup")
        .main(cx)
        .label(words.get(Text::Done))
        .on_click(|_, _, cx| act(RelayAct::GoBack, cx));
    page()
        .child(top)
        .child(note(words.get(Text::LetHostsUseRelay), cx))
        .when(!state.hosts.is_empty(), |page| page.child(group(hosts, cx)))
        .child(buttons([new_host, done]))
}

impl RelayView {
    pub fn new(desktop: Entity<Desktop>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.follow(window, cx);
            cx.notify();
        })
        .detach();
        cx.observe_global::<OnClipboard>(|_, cx| cx.notify())
            .detach();
        let mut this = Self {
            desktop,
            typing: None,
            account: None,
            revealed: None,
        };
        this.follow(window, cx);
        this
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = shown(self.desktop.read(cx).state()).cloned();
        let stage = match &page {
            Some(RelayPage::SetUp(setup)) => Some(&setup.stage),
            _ => None,
        };
        match stage {
            Some(RelaySetupStage::EnterToken(_)) if self.typing.is_none() => {
                self.start_typing(window, cx);
            }
            Some(RelaySetupStage::EnterToken(_)) => {}
            _ => self.typing = None,
        }
        self.account = match stage {
            Some(RelaySetupStage::ChooseAccount(accounts)) => self
                .account
                .take()
                .filter(|chosen| accounts.iter().any(|account| account.id == *chosen))
                .or_else(|| accounts.first().map(|account| account.id.clone())),
            _ => None,
        };
        if !matches!(&page, Some(RelayPage::OnHost(on_host)) if Some(on_host.code()) == self.revealed.as_deref())
        {
            self.revealed = None;
        }
    }

    fn start_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hint = Text::PasteToken.in_language(self.desktop.read(cx).state().language);
        let token = cx.new(|cx| InputState::new(window, cx).placeholder(hint).masked(true));
        token.update(cx, |token, cx| token.focus(window, cx));
        let typed = cx.subscribe(&token, |this, _, event, cx| match event {
            InputEvent::PressEnter { .. } => this.submit(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        self.typing = Some(Typing {
            token,
            _typed: typed,
        });
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let typed = self.typing.as_ref();
        let typed = typed.map(|typing| typing.token.read(cx).value().trim().to_owned());
        if let Some(token) = typed.filter(|token| !token.is_empty()) {
            self.typing = None;
            act(RelayAct::Submit(Typed::new(token)), cx);
            cx.notify();
        }
    }

    fn enter_token(
        &self,
        setup: &RelaySetup,
        trouble: Option<RelayTrouble>,
        shown: (&State, &Words),
        cx: &Context<Self>,
    ) -> Div {
        let (state, words) = shown;
        let label = words.get(Text::CloudflareToken);
        let typing = self.typing.as_ref();
        let is_empty = typing.is_none_or(|typing| typing.token.read(cx).value().trim().is_empty());
        let (kept_on, _) = token_storage(cx);
        let told = words.get(Text::TokenGoesOnlyToCloudflare);
        let told = told.replace("{where}", words.get(kept_on));
        let field = v_flex()
            .w_full()
            .gap(layout::GAP)
            .children(typing.map(|typing| {
                Input::new(&typing.token)
                    .id("cloudflare-token")
                    .aria_label(label)
            }))
            .child(small_note(&told, cx));
        let trouble = trouble.map(|trouble| {
            let (title, next) = explain(trouble);
            let create = open_token_page("create-another-token", Text::CreateToken, words, cx);
            let (title, next) = (words.get(title), words.get(next));
            outcome(Mark::Trouble, title, Some(next), Some(create), cx)
        });
        let submit = Button::new("submit-token")
            .main(cx)
            .label(words.get(name_of_setup(setup, state)))
            .when(is_empty, |button| {
                button
                    .bg(theme::color(Token::DisabledFill, cx))
                    .text_color(cx.theme().muted_foreground)
            })
            .disabled(is_empty)
            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)));
        page()
            .children(trouble)
            .when(setup.renews.is_none(), |page| {
                page.child(note(words.get(Text::RelayExplained), cx))
            })
            .child(step(
                "1",
                words.get(Text::CreateTokenWith),
                permissions(words, cx),
                cx,
            ))
            .child(step("2", words.get(Text::PasteTokenHere), field, cx))
            .child(buttons([
                go_back("cancel-relay-setup", Text::Cancel, words).plain(cx),
                submit,
            ]))
    }

    fn choose_account(&self, accounts: &[RelayAccount], words: &Words, cx: &Context<Self>) -> Div {
        let chosen = self.account.clone();
        let choices = accounts.iter().enumerate().map(|(place, account)| {
            let id = account.id.clone();
            Radio::new(("relay-account", place))
                .label(account.name.clone())
                .checked(chosen.as_ref() == Some(&account.id))
                .on_change(cx.listener(move |this, _, _, cx| {
                    this.account = Some(id.clone());
                    cx.notify();
                }))
        });
        let name = words.get(Text::ChooseCloudflareAccount);
        let go_on = Button::new("use-relay-account")
            .main(cx)
            .label(words.get(Text::Continue))
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(account) = this.account.clone() {
                    act(RelayAct::ChooseAccount(account), cx);
                }
            }));
        page()
            .child(heading(name, layout::WELCOME_TEXT))
            .child(
                card(cx).child(
                    RadioGroup::new("relay-accounts")
                        .aria_label(name)
                        .flex()
                        .flex_col()
                        .gap(layout::WIDE_GAP)
                        .children(choices),
                ),
            )
            .child(buttons([
                go_back("cancel-relay-setup", Text::Cancel, words).plain(cx),
                go_on,
            ]))
    }

    fn setup(&self, setup: &RelaySetup, state: &State, words: &Words, cx: &Context<Self>) -> Div {
        use RelaySetupStage::*;
        match &setup.stage {
            EnterToken(trouble) => self.enter_token(setup, *trouble, (state, words), cx),
            Looking => looking(words, cx),
            Working(step) => working(*step, setup.renews.is_some(), words, cx),
            ChooseAccount(accounts) => self.choose_account(accounts, words, cx),
            Failed(trouble) => failed(*trouble, words, cx),
            Ready { address, found } => ready(address, found.as_deref(), state, words, cx),
        }
    }

    fn code_box(&self, code: &str, words: &Words, cx: &Context<Self>) -> Div {
        let is_shown = self.revealed.as_deref() == Some(code);
        let accent = theme::color(Token::AccentText, cx);
        let (shown, read) = match is_shown {
            true => (
                code.to_owned(),
                format!("{}, {code}", words.get(Text::SetupCode)),
            ),
            false => (
                HIDDEN_CODE.to_owned(),
                words.get(Text::SetupCodeHidden).to_owned(),
            ),
        };
        let (label, spoken) = match is_shown {
            true => (Text::HideCode, Text::HideSetupCode),
            false => (Text::ShowCode, Text::ShowSetupCode),
        };
        let reveal = {
            let code = code.to_owned();
            text_button("reveal-setup-code", accent, cx)
                .flex_none()
                .label(words.get(label))
                .accessibility_label(words.get(spoken))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.revealed = (!is_shown).then(|| code.clone());
                    cx.notify();
                }))
        };
        let copy = {
            let code = code.to_owned();
            Button::new("copy-setup-code")
                .plain(cx)
                .flex_none()
                .icon(IconName::Copy)
                .label(words.copying(Text::Copy, cx))
                .accessibility_label(words.copying(Text::CopySetupCode, cx))
                .on_click(move |_, _, cx| setup_code::copy(&code, cx))
        };
        h_flex()
            .w_full()
            .gap(layout::GAP)
            .p(layout::COMMAND_INSET)
            .pl(layout::WIDE_GAP)
            .rounded(habits(cx).card_radius)
            .border_1()
            .border_color(cx.theme().border)
            .bg(theme::color(Token::Page, cx))
            .child(
                labelled("setup-code", Role::Label, read.into())
                    .flex_1()
                    .min_w_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(shown),
            )
            .child(reveal)
            .child(copy)
    }

    fn on_host(
        &self,
        on_host: &RelayOnHost,
        state: &State,
        words: &Words,
        cx: &Context<Self>,
    ) -> Div {
        let host = on_host.host.as_ref().map(|host| host_named(state, host));
        let about = |text| words.about(text, host.as_deref().unwrap_or_default());
        let replaces = on_host.replaces_another && on_host.is_unfinished();
        let replaces = replaces.then(|| {
            let title = words.get(Text::HostSwitchesRelay);
            let told = words.get(Text::OldRelayDevices);
            outcome(Mark::Caution, title, Some(told), None, cx)
        });
        match on_host.stage {
            RelayOnHostStage::Done => {
                let title = about(Text::HostRelayReady);
                let done = go_back("finish-host-relay", Text::Done, words).main(cx);
                let told = on_host.is_newly_added;
                let told = told.then(|| words.get(Text::RelayAddedLast));
                return page()
                    .child(outcome(Mark::Good, &title, told, None, cx))
                    .child(buttons([done]));
            }
            RelayOnHostStage::NotAdded(why) => {
                let title = about(Text::RelayNotAdded);
                let told = match why {
                    NotOnRelay::ReadOnly => Text::WhyReadOnly,
                    NotOnRelay::ThroughRelay => Text::RelayNeedsDirect,
                    NotOnRelay::OldMayHaveStopped => Text::OldRelayMayHaveStopped,
                    NotOnRelay::Unsettled => Text::RelayNotAddedNext,
                };
                let again = (why != NotOnRelay::ReadOnly).then(|| check_host(words, cx));
                let told = Some(words.get(told));
                let done = go_back("finish-host-relay", Text::Done, words).main(cx);
                return page()
                    .child(outcome(Mark::Caution, &title, told, again, cx))
                    .child(buttons([done]));
            }
            RelayOnHostStage::HostTooOld => {
                let title = words.get(Text::UpdateServiceFirst);
                let again = check_host(words, cx);
                return page()
                    .child(outcome(Mark::Info, title, None, Some(again), cx))
                    .child(Command::new("update-host-service", UPDATE, words))
                    .child(buttons([leave_code("cancel-host-relay", words, cx)]));
            }
            RelayOnHostStage::Waiting | RelayOnHostStage::NotYet => {}
        }
        let steps = match host {
            Some(_) => about(Text::RelayStepsForHost),
            None => words.get(Text::RelayStepsForNewHost).to_owned(),
        };
        let code = v_flex()
            .w_full()
            .gap(layout::GAP)
            .child(self.code_box(on_host.code(), words, cx))
            .when(setup_code::is_copied(on_host.code(), cx), |shown| {
                let copied = SharedString::from(words.copying(Text::SetupCodeCopied, cx));
                shown.child(
                    labelled("setup-code-copied", Role::Status, copied.clone())
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(copied),
                )
            })
            .child(small_note(words.get(Text::SetupCodeIsSecret), cx));
        let (last, after) = match (&host, on_host.stage) {
            (None, _) => {
                let title = words.get(Text::HostShowsLink);
                let told = words.get(Text::PasteLinkInAddHost);
                let add = add_host(words, cx);
                let shown = outcome(Mark::Info, title, Some(told), Some(add), cx);
                (None, vec![shown])
            }
            (Some(_), RelayOnHostStage::NotYet) => {
                (None, not_yet(&about(Text::HostNotOnRelay), words, cx))
            }
            (Some(_), _) => {
                let waiting = about(Text::WaitingForHostRelay);
                let waiting = outcome(Mark::Busy, &waiting, None, None, cx);
                let told = about(Text::RelayAfterSetup);
                (Some(step("3", &told, waiting, cx)), Vec::new())
            }
        };
        let end = match host {
            Some(_) => leave_code("cancel-host-relay", words, cx),
            None => go_back("finish-host-relay", Text::Done, words).main(cx),
        };
        page()
            .children(replaces)
            .child(paragraph(&steps))
            .child(step(
                "1",
                words.get(Text::RunOnHostTerminal),
                Command::new("relay-setup-command", RELAY_SETUP_COMMAND, words)
                    .told_as(Copies::CommandInStep("1")),
                cx,
            ))
            .child(step("2", words.get(Text::PasteSetupCode), code, cx))
            .children(last)
            .children(after)
            .child(buttons([end]))
    }
}

fn check_host(words: &Words, cx: &App) -> Button {
    Button::new("check-host-relay")
        .plain(cx)
        .label(words.get(Text::CheckAgain))
        .on_click(|_, _, cx| act(RelayAct::CheckHost, cx))
}

fn not_yet(title: &str, words: &Words, cx: &App) -> Vec<Div> {
    let told = words.get(Text::HostNotOnRelayNext);
    let again = check_host(words, cx);
    let new = Button::new("make-new-code")
        .plain(cx)
        .label(words.get(Text::MakeNewCode))
        .on_click(|_, _, cx| act(RelayAct::MakeNewCode, cx));
    let (whole, one_line) = (Text::CopyWholeCode, Text::CodeIsOneLine);
    vec![
        outcome(Mark::Caution, title, Some(told), Some(again), cx),
        outcome(
            Mark::Info,
            &words.copying(whole, cx),
            Some(words.get(one_line)),
            Some(new),
            cx,
        ),
    ]
}

fn leave_code(id: &'static str, words: &Words, cx: &App) -> Button {
    let words = *words;
    Button::new(id)
        .plain(cx)
        .label(words.get(Text::Cancel))
        .on_click(move |_, window, cx| {
            let page = app::desktop(cx).read(cx).state().relay_page.clone();
            leaving(page.as_ref(), &words, window, cx, |cx| {
                act(RelayAct::GoBack, cx);
            });
        })
}

impl Render for RelayView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state().clone();
        let words = Words(state.language);
        match shown(&state) {
            Some(RelayPage::Service(address)) => match service(&state, address) {
                Some(service) => service_page(service, &state, &words, cx),
                None => div(),
            },
            Some(RelayPage::SetUp(setup)) => self.setup(setup, &state, &words, cx),
            Some(RelayPage::OnHost(on_host)) => self.on_host(on_host, &state, &words, cx),
            None => div(),
        }
    }
}
