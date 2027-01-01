#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use async_channel::{Receiver, Sender, bounded};
use gpui_kit::test::{ElementSnapshot, TestQueryExt, TestWindowExt};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Background, ClipboardItem, ElementId, KeyUpEvent,
    Keystroke, MouseMoveEvent, OwnedMenuItem, PlatformInput, Role, ScrollDelta, TestAppContext,
    VisualTestContext, Window, point, px, size,
};
use image::{DynamicImage, ImageFormat, RgbaImage};
use purrdr_desktop::{
    Answer, Browser, Clicks, DisplayNeeds, Dock, LoginItem, LoginItemNews, MenuLine, MenuPlace,
    Notifier, Opening, Permissions, Question, Sounds, System, SystemFiles, SystemPanels, Tray,
    TrayChoice, TrayEvents, TrayItem, TrayLook, TrayPresence, Withdrawn, start_as,
    tell_display_needs, use_browser, use_dock, use_system_files, use_system_panels,
};
use purrdr_desktop_core::{
    Action, Desktop, Language, LanguageChoice, LoginItemStatus, Notification,
    NotificationPermission, NotificationTag,
};
use purrdr_desktop_testing::Computer;
use serde_json::Value;

const ON_GUIDE: &str = "pair-command";

pub const ADD_HOST: &str = add_host_keys(System::CURRENT);
pub const fn add_host_keys(system: System) -> &'static str {
    match system {
        System::Mac => "shift-cmd-n",
        System::Windows | System::Linux => "ctrl-shift-n",
    }
}
pub const PASTE: &str = if cfg!(target_os = "macos") {
    "cmd-v"
} else {
    "ctrl-v"
};
pub const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

pub fn drawn(width: u32, height: u32) -> Vec<u8> {
    let mut content = Cursor::new(Vec::new());
    DynamicImage::from(RgbaImage::new(width, height))
        .write_to(&mut content, ImageFormat::Png)
        .expect("圖片");
    content.into_inner()
}

pub fn paste_link(screen: &mut Screen) {
    let link = screen.computer.host.link();
    screen
        .cx
        .update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(link)));
    screen.press(PASTE);
}

pub fn pair(screen: &mut Screen) {
    screen.press(add_host_keys(screen.system));
    paste_link(screen);
    screen.press("enter");
}

pub fn add_host(screen: &mut Screen, name: &str) {
    pair(screen);
    screen.computer.host.approve();
    screen.settle();
    names_host(screen, name);
}

pub fn names_host(screen: &mut Screen, name: &str) {
    screen.press(SELECT_ALL);
    type_text(screen, name);
    let main = screen.main;
    screen.click(main, "show-chats");
    let asks = screen.step(main, |window, _| window.try_find("not-now").is_some());
    if asks {
        screen.click(main, "not-now");
    }
}

pub fn open_hosts_page(screen: &mut Screen) -> AnyWindowHandle {
    let main = screen.main;
    if screen.system == System::Mac {
        screen.press("cmd-,");
        let settings = screen.other_window().expect("設定視窗已開啟");
        screen.click(settings, "category-hosts");
        return settings;
    }
    screen.click(main, "hosts");
    screen.other_window().expect("設定視窗已開啟")
}

pub fn is_tall(screen: &mut Screen, settings: AnyWindowHandle) {
    let tall = size(px(720.), px(1400.));
    screen.cx.simulate_window_resize(settings, tall);
    screen.settle();
}

pub fn open_tall_hosts(screen: &mut Screen) -> AnyWindowHandle {
    screen.resize(1080.);
    let settings = open_hosts_page(screen);
    is_tall(screen, settings);
    settings
}

pub fn open_host_page(screen: &mut Screen) -> AnyWindowHandle {
    let settings = open_tall_hosts(screen);
    screen.click(settings, ("show-host", 0_usize));
    settings
}

pub fn check_for_updates(screen: &mut Screen) {
    let main = screen.main;
    let mut actions = purrdr_desktop::COMMANDS
        .iter()
        .filter_map(|command| command.action());
    let check = actions.find(|action| action.name() == "purrdr::CheckForUpdates");
    screen.step(main, |window, cx| {
        window.dispatch_action(check.expect("檢查更新"), cx);
    });
}

pub fn type_text(screen: &mut Screen, text: &str) {
    let window = screen.other_window().unwrap_or(screen.main);
    screen.cx.simulate_input(window, text);
    screen.settle();
}

pub fn menu_item(window: &Window, name: &str) -> Option<ElementSnapshot> {
    let mut items = window.find_all_by_role(Role::MenuItem).into_iter();
    items.find(|item| item.label() == Some(name))
}

pub fn strike(screen: &mut Screen, key: &'static str) {
    let keystroke = Keystroke::parse(key).expect("按鍵");
    let window = screen.other_window().unwrap_or(screen.main);
    screen.press(key);
    let mut window = VisualTestContext::from_window(window, screen.cx);
    window.simulate_event(KeyUpEvent { keystroke });
    screen.settle();
}

pub fn in_chinese<'a>(
    computer: Computer,
    system: System,
    cx: &'a mut TestAppContext,
) -> Screen<'a> {
    let language = LanguageChoice::Fixed(Language::TraditionalChinese);
    computer
        .open("en-US")
        .apply(Action::ChooseLanguage(language));
    let mut screen = Screen::open_with(computer, system, Notices::default(), cx);
    screen.resize(1180.);
    screen
}

pub fn misses(screen: &mut Screen, window: AnyWindowHandle, texts: &[&str]) -> Vec<String> {
    let read = screen.read_by_screen_reader(window).join("\n");
    let missing = texts.iter().filter(|text| !read.contains(**text));
    let missing: Vec<_> = missing.map(|text| (*text).to_owned()).collect();
    if !missing.is_empty() {
        eprintln!("畫面上有：\n{read}\n");
    }
    missing
}

pub fn says(screen: &mut Screen, window: AnyWindowHandle, texts: &[&str]) {
    assert_eq!(misses(screen, window, texts), Vec::<String>::new());
}

pub fn mentions(screen: &mut Screen, window: AnyWindowHandle, text: &str) -> bool {
    screen
        .read_by_screen_reader(window)
        .join("\n")
        .contains(text)
}

pub fn pick_chat(screen: &mut Screen, name: &str) {
    let main = screen.main;
    let read = screen.read_by_screen_reader(main);
    let mut rows = read.into_iter().filter(|label| {
        label.starts_with(&format!("{name}, ")) || label.starts_with(&format!("{name}，"))
    });
    let row = rows.next().expect("聊天在列表裡");
    screen.click_label(main, &row);
}

pub fn tab_until(
    screen: &mut Screen,
    window: AnyWindowHandle,
    is_there: impl Fn(&Window) -> bool,
) -> bool {
    (0..80).any(|_| {
        screen.press_in(window, "tab");
        screen.step(window, |window, _| is_there(window))
    })
}

pub const LEDGER: &str = "/home/ada/ledger";

pub fn there(name: &str) -> String {
    format!("{LEDGER}/{name}")
}

pub fn with_files<'a>(
    system: System,
    names: &[&str],
    cx: &'a mut TestAppContext,
) -> (Screen<'a>, AnyWindowHandle) {
    let mut screen = Screen::open_as(system, cx);
    screen.resize(1080.);
    add_host(&mut screen, "Studio Mac");
    for name in names {
        screen
            .computer
            .host
            .managed_files()
            .has_file(&there(name), name);
    }
    let files = open_files(&mut screen);
    screen.click(files, "allow-files");
    screen.double_click(files, LEDGER.to_owned());
    (screen, files)
}

pub fn open_files(screen: &mut Screen) -> AnyWindowHandle {
    let known = screen.cx.windows();
    let main = screen.main;
    let keys = match screen.system {
        System::Mac => "shift-cmd-o",
        System::Windows | System::Linux => "ctrl-shift-o",
    };
    screen.press_in(main, keys);
    screen.opened_since(&known).expect("檔案視窗已開啟")
}

#[derive(Clone, Default)]
pub struct Notices(Rc<RefCell<Noticed>>);

#[derive(Default)]
struct Noticed {
    permissions: Option<Permissions>,
    permission: NotificationPermission,
    dock_number_is_blocked: bool,
    times_looked_up: usize,
    has_no_settings: bool,
    sounds: Option<Sounds>,
    has_no_sound: bool,
    opened_settings: usize,
    clicks: Option<Clicks>,
    clicked_before: Option<NotificationTag>,
    asked: usize,
    shown: Vec<Notification>,
    withdrawn: Vec<NotificationTag>,
    times_all_withdrawn: usize,
    never_withdraws: bool,
    withdrawing: Option<Withdrawn>,
}

impl Notices {
    pub fn clicked_before(tag: NotificationTag) -> Self {
        let notices = Self::default();
        notices.0.borrow_mut().clicked_before = Some(tag);
        notices
    }

    pub fn permission_is(&self, permission: NotificationPermission) {
        self.0.borrow_mut().permission = permission;
    }

    pub fn dock_number_is_blocked(&self, is_blocked: bool) {
        self.0.borrow_mut().dock_number_is_blocked = is_blocked;
    }

    pub fn times_looked_up(&self) -> usize {
        self.0.borrow().times_looked_up
    }

    pub fn has_no_settings(&self) {
        self.0.borrow_mut().has_no_settings = true;
    }

    pub fn sound_is(&self, has_sound: bool) {
        self.0.borrow_mut().has_no_sound = !has_sound;
    }

    pub fn times_settings_opened(&self) -> usize {
        self.0.borrow().opened_settings
    }

    pub fn times_asked(&self) -> usize {
        self.0.borrow().asked
    }

    pub fn shown(&self) -> Vec<Notification> {
        self.0.borrow().shown.clone()
    }

    pub fn withdrawn(&self) -> Vec<NotificationTag> {
        self.0.borrow().withdrawn.clone()
    }

    pub fn times_all_withdrawn(&self) -> usize {
        self.0.borrow().times_all_withdrawn
    }

    pub fn never_withdraws(&self) {
        self.0.borrow_mut().never_withdraws = true;
    }

    pub fn click(&self, tag: &NotificationTag) {
        let noticed = self.0.borrow();
        noticed
            .clicks
            .as_ref()
            .expect("有人在聽")
            .click(tag.as_str());
    }
}

impl Notifier for Notices {
    fn listen(&self, clicks: Clicks, permissions: Permissions, sounds: Sounds) {
        self.0.borrow_mut().sounds = Some(sounds);
        self.0.borrow_mut().permissions = Some(permissions);
        if let Some(tag) = self.0.borrow_mut().clicked_before.take() {
            clicks.click(tag.as_str());
        }
        self.0.borrow_mut().clicks = Some(clicks);
    }

    fn ask_permission(&self) {
        self.0.borrow_mut().asked += 1;
        self.look_up_permission();
    }

    fn look_up_permission(&self) {
        self.0.borrow_mut().times_looked_up += 1;
        let noticed = self.0.borrow();
        let permissions = noticed.permissions.as_ref().expect("有人在聽");
        permissions.tell(noticed.permission);
        permissions.tell_dock_number_is_blocked(noticed.dock_number_is_blocked);
    }

    fn look_up_sound(&self) {
        let noticed = self.0.borrow();
        let sounds = noticed.sounds.as_ref().expect("有人在聽");
        sounds.tell(!noticed.has_no_sound);
    }

    fn has_settings(&self) -> bool {
        !self.0.borrow().has_no_settings
    }

    fn open_settings(&self) {
        self.0.borrow_mut().opened_settings += 1;
    }

    fn show(&self, notification: &Notification) {
        self.0.borrow_mut().shown.push(notification.clone());
    }

    fn withdraw(&self, tag: &NotificationTag) {
        self.0.borrow_mut().withdrawn.push(tag.clone());
    }

    fn withdraw_all(&self, withdrawn: Withdrawn) {
        let mut noticed = self.0.borrow_mut();
        noticed.times_all_withdrawn += 1;
        let never_withdraws = noticed.never_withdraws;
        noticed.withdrawing = never_withdraws.then_some(withdrawn);
    }
}

#[derive(Clone, Default)]
pub struct TrayArea(Rc<RefCell<Placed>>);

struct Placed {
    events: Option<TrayEvents>,
    look: Option<TrayLook>,
    times_shown: usize,
    presence: TrayPresence,
}

impl Default for Placed {
    fn default() -> Self {
        Self {
            events: None,
            look: None,
            times_shown: 0,
            presence: TrayPresence::There,
        }
    }
}

impl TrayArea {
    fn being(presence: TrayPresence) -> Self {
        let area = Self::default();
        area.0.borrow_mut().presence = presence;
        area
    }

    pub fn missing() -> Self {
        Self::being(TrayPresence::Missing)
    }

    pub fn unknown() -> Self {
        Self::being(TrayPresence::Unknown)
    }

    pub fn becomes(&self, presence: TrayPresence) {
        self.0.borrow_mut().presence = presence;
        self.ask_again();
    }

    pub fn look(&self) -> Option<TrayLook> {
        self.0.borrow().look.clone()
    }

    pub fn times_shown(&self) -> usize {
        self.0.borrow().times_shown
    }

    pub fn has_dot(&self) -> bool {
        self.look().expect("圖示").needs_you
    }

    pub fn menu(&self) -> Vec<String> {
        let items = self.look().expect("圖示").items.into_iter();
        let names = items.map(|item| match item {
            TrayItem::Heading(name) => format!("[{name}]"),
            TrayItem::Separator => "-".to_owned(),
            TrayItem::Choice { name, .. } => name,
        });
        names.collect()
    }

    pub fn choice(&self, wanted: &str) -> TrayChoice {
        let mut items = self.look().expect("圖示").items.into_iter();
        let found = items.find_map(|item| match item {
            TrayItem::Choice { name, choice } if name == wanted => Some(choice),
            _ => None,
        });
        found.expect("選單項目")
    }

    pub fn pick(&self, choice: TrayChoice) {
        self.0
            .borrow()
            .events
            .as_ref()
            .expect("有人在聽")
            .pick(choice);
    }

    pub fn ask_again(&self) {
        self.0
            .borrow()
            .events
            .as_ref()
            .expect("有人在聽")
            .ask_again();
    }
}

impl Tray for TrayArea {
    fn listen(&self, events: TrayEvents) {
        self.0.borrow_mut().events = Some(events);
    }

    fn show(&self, look: Option<&TrayLook>) {
        let mut placed = self.0.borrow_mut();
        placed.look = look.cloned();
        placed.times_shown += 1;
    }

    fn presence(&self) -> TrayPresence {
        self.0.borrow().presence
    }
}

#[derive(Clone, Default)]
pub struct DockIcon(Rc<Cell<Option<usize>>>);

impl DockIcon {
    pub fn number(&self) -> Option<usize> {
        self.0.get()
    }
}

impl Dock for DockIcon {
    fn show(&self, number: Option<usize>) {
        self.0.set(number);
    }
}

#[derive(Clone, Default)]
pub struct Startup(Rc<RefCell<Registered>>);

#[derive(Default)]
struct Registered {
    news: Option<LoginItemNews>,
    status: LoginItemStatus,
    refusal: Option<LoginItemStatus>,
    is_slow: bool,
    changes: Vec<bool>,
}

impl Startup {
    pub fn becomes(&self, status: LoginItemStatus) {
        self.0.borrow_mut().status = status;
    }

    pub fn refuses_with(&self, refusal: Option<LoginItemStatus>) {
        self.0.borrow_mut().refusal = refusal;
    }

    pub fn is_slow(&self) {
        self.0.borrow_mut().is_slow = true;
    }

    pub fn changes(&self) -> Vec<bool> {
        self.0.borrow().changes.clone()
    }

    fn news(&self) -> LoginItemNews {
        self.0.borrow().news.clone().expect("有人在聽")
    }

    pub fn answers(&self) {
        let (refusal, status) = {
            let registered = self.0.borrow();
            (registered.refusal, registered.status)
        };
        self.news().turned(refusal.unwrap_or(status));
    }
}

impl LoginItem for Startup {
    fn listen(&self, news: LoginItemNews) {
        self.0.borrow_mut().news = Some(news);
    }

    fn look_up(&self) {
        let status = self.0.borrow().status;
        self.news().found(status);
    }

    fn turn(&self, on: bool) {
        let mut registered = self.0.borrow_mut();
        registered.changes.push(on);
        let is_slow = registered.is_slow;
        if registered.refusal.is_none() {
            registered.status = if on {
                LoginItemStatus::On
            } else {
                LoginItemStatus::Off
            };
        }
        drop(registered);
        if !is_slow {
            self.answers();
        }
    }
}

#[derive(Clone, Default)]
pub struct Panels(Rc<RefCell<OnScreen>>);

#[derive(Default)]
struct OnScreen {
    menu: Option<(Vec<MenuLine>, MenuPlace, Sender<usize>)>,
    question: Option<(Question, Sender<bool>)>,
    choice: Option<(Question, String, Sender<Answer>)>,
}

impl Panels {
    pub fn menu(&self) -> Option<Vec<MenuLine>> {
        let shown = self.0.borrow();
        shown.menu.as_ref().map(|(lines, ..)| lines.clone())
    }

    pub fn menu_place(&self) -> MenuPlace {
        self.0.borrow().menu.as_ref().expect("選單").1
    }

    pub fn question(&self) -> Option<Question> {
        let shown = self.0.borrow();
        shown.question.as_ref().map(|(asked, _)| asked.clone())
    }

    pub fn choice(&self) -> Option<(Question, String)> {
        let shown = self.0.borrow();
        let asked = shown.choice.as_ref();
        asked.map(|(asked, other, _)| (asked.clone(), other.clone()))
    }

    fn choose(&self, wanted: Answer) {
        let (_, _, answer) = self.0.borrow_mut().choice.take().expect("問題");
        answer.try_send(wanted).expect("有人在等");
    }

    fn pick(&self, wanted: &str) {
        let (lines, _, picked) = self.0.borrow_mut().menu.take().expect("選單");
        let mut lines = lines.iter();
        let line = lines.position(|line| {
            matches!(line, MenuLine::Choice { name, is_disabled: false, .. } | MenuLine::Pictured { name, is_disabled: false, .. } if name == wanted)
        });
        picked
            .try_send(line.expect("可以選的項目"))
            .expect("有人在等");
    }

    fn answer(&self, yes: bool) {
        let (_, answer) = self.0.borrow_mut().question.take().expect("問題");
        answer.try_send(yes).expect("有人在等");
    }
}

#[derive(Clone, Default)]
pub struct WebBrowser(Rc<RefCell<Opened>>);

#[derive(Default)]
struct Opened {
    pages: Vec<&'static str>,
    is_missing: bool,
}

impl WebBrowser {
    pub fn is_missing(&self) {
        self.0.borrow_mut().is_missing = true;
    }

    pub fn opened(&self) -> Vec<&'static str> {
        self.0.borrow().pages.clone()
    }
}

impl Browser for WebBrowser {
    fn open(&self, page: &'static str) -> Receiver<bool> {
        let (opened, answer) = bounded(1);
        let mut browser = self.0.borrow_mut();
        browser.pages.push(page);
        opened.try_send(!browser.is_missing).expect("有人在等");
        answer
    }
}

impl SystemPanels for Panels {
    fn menu(&self, lines: &[MenuLine], place: MenuPlace, _: &Window) -> Receiver<usize> {
        let (picked, answer) = bounded(1);
        self.0.borrow_mut().menu = Some((lines.to_vec(), place, picked));
        answer
    }

    fn ask(&self, question: &Question, _: &Window) -> Receiver<bool> {
        let (told, answer) = bounded(1);
        self.0.borrow_mut().question = Some((question.clone(), told));
        answer
    }

    fn ask_among_three(&self, question: &Question, other: &str, _: &Window) -> Receiver<Answer> {
        let (told, answer) = bounded(1);
        self.0.borrow_mut().choice = Some((question.clone(), other.to_owned(), told));
        answer
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenedBy {
    App,
    QuickLook,
}

#[derive(Clone, Default)]
pub struct OpenedFiles(Rc<RefCell<Vec<(OpenedBy, PathBuf)>>>);

impl OpenedFiles {
    pub fn take(&self) -> Vec<(OpenedBy, PathBuf)> {
        self.0.take()
    }
}

impl SystemFiles for OpenedFiles {
    fn open(&self, file: &Path, _: &mut App) {
        let opened = (OpenedBy::App, file.to_owned());
        self.0.borrow_mut().push(opened);
    }

    fn quick_look(&self, file: &Path, _: &mut App) {
        let opened = (OpenedBy::QuickLook, file.to_owned());
        self.0.borrow_mut().push(opened);
    }
}

const HAND_OVERS: usize = 3;

pub struct Screen<'a> {
    pub cx: &'a mut TestAppContext,
    pub main: AnyWindowHandle,
    pub computer: Computer,
    pub system: System,
    pub notices: Notices,
    pub tray: TrayArea,
    pub dock: DockIcon,
    pub startup: Startup,
    pub panels: Panels,
    pub opened: OpenedFiles,
    pub browser: WebBrowser,
    pub needs: Rc<Cell<DisplayNeeds>>,
}

impl<'a> Screen<'a> {
    pub fn open(cx: &'a mut TestAppContext) -> Self {
        Self::open_after(None, cx)
    }

    pub fn open_after(last_time: Option<Action>, cx: &'a mut TestAppContext) -> Self {
        let computer = Computer::new();
        if let Some(action) = last_time {
            computer.open("en-US").apply(action);
        }
        Self::open_on(computer, cx)
    }

    pub fn open_as(system: System, cx: &'a mut TestAppContext) -> Self {
        Self::open_with(Computer::new(), system, Notices::default(), cx)
    }

    pub fn open_on(computer: Computer, cx: &'a mut TestAppContext) -> Self {
        Self::open_with(computer, System::CURRENT, Notices::default(), cx)
    }

    pub fn open_with(
        computer: Computer,
        system: System,
        notices: Notices,
        cx: &'a mut TestAppContext,
    ) -> Self {
        Self::open_beside(TrayArea::default(), computer, system, notices, cx)
    }

    pub fn open_beside(
        tray: TrayArea,
        computer: Computer,
        system: System,
        notices: Notices,
        cx: &'a mut TestAppContext,
    ) -> Self {
        let desktop = computer.open("en-US");
        cx.update(|cx| cx.set_reduce_motion(true));
        let notifier = Rc::new(notices.clone());
        let shown_in = Rc::new(tray.clone());
        let dock = DockIcon::default();
        let startup = Startup::default();
        let login_item = Rc::new(startup.clone());
        let panels = Panels::default();
        let opened = OpenedFiles::default();
        let browser = WebBrowser::default();
        let needs = Rc::new(Cell::new(DisplayNeeds::default()));
        let told = needs.clone();
        cx.update(|cx| {
            use_system_panels(Rc::new(panels.clone()), cx);
            use_system_files(Rc::new(opened.clone()), cx);
            use_dock(Rc::new(dock.clone()), cx);
            use_browser(Rc::new(browser.clone()), cx);
            tell_display_needs(move || told.get(), cx);
            start_as(
                system,
                Opening::ByHand,
                desktop,
                notifier,
                shown_in,
                login_item,
                cx,
            )
        });
        cx.run_until_parked();
        let main = *cx.windows().first().expect("主視窗已開啟");
        let mut screen = Self {
            cx,
            main,
            computer,
            system,
            notices,
            tray,
            dock,
            startup,
            panels,
            opened,
            browser,
            needs,
        };
        screen.settle();
        screen
    }

    pub fn settle(&mut self) {
        for _ in 0..HAND_OVERS {
            self.computer.settle();
            self.cx.run_until_parked();
        }
    }

    pub fn saved(&self) -> Desktop {
        self.computer.wait(Duration::from_secs(1));
        self.computer.open("en-US")
    }

    pub fn resize(&mut self, width: f32) {
        self.resize_to(width, 600.);
    }

    pub fn resize_to(&mut self, width: f32, height: f32) {
        self.cx
            .simulate_window_resize(self.main, size(px(width), px(height)));
        self.cx.run_until_parked();
    }

    pub fn other_window(&self) -> Option<AnyWindowHandle> {
        self.cx
            .windows()
            .into_iter()
            .find(|window| *window != self.main)
    }

    pub fn opened_since(&self, known: &[AnyWindowHandle]) -> Option<AnyWindowHandle> {
        let mut windows = self.cx.windows().into_iter();
        windows.find(|window| !known.contains(window))
    }

    pub fn is_open(&self, window: AnyWindowHandle) -> bool {
        self.cx.windows().contains(&window)
    }

    pub fn title_of(&mut self, window: AnyWindowHandle) -> Option<String> {
        VisualTestContext::from_window(window, self.cx).window_title()
    }

    pub fn double_click(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) {
        let id = id.into();
        self.step(window, |window, cx| {
            window.double_click(id, cx);
        });
    }

    pub fn right_click(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) {
        let id = id.into();
        self.step(window, |window, cx| {
            window.right_click(id, cx);
        });
    }

    pub fn close(&mut self, window: AnyWindowHandle) {
        let closes = VisualTestContext::from_window(window, self.cx).simulate_close();
        if closes {
            self.step(window, |window, _| window.remove_window());
        }
        self.settle();
    }

    pub fn write_in(&mut self, window: AnyWindowHandle, text: &str) {
        self.cx.simulate_input(window, text);
        self.settle();
    }

    pub fn step<R>(
        &mut self,
        window: AnyWindowHandle,
        action: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let result = self
            .cx
            .update_window(window, |_, window, cx| {
                window.render_frame(cx);
                let result = action(window, cx);
                window.render_frame(cx);
                result
            })
            .expect("視窗仍開著");
        self.settle();
        result
    }

    pub fn click(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) {
        let id = id.into();
        self.step(window, |window, cx| {
            let wanted = window.try_find(id.clone());
            let wanted = wanted.filter(|wanted| !wanted.visible());
            if let Some((wanted, shown)) = wanted.zip(window.try_find(ON_GUIDE)) {
                let away = shown.bounds().center().y - wanted.bounds().center().y;
                window.scroll(ON_GUIDE, ScrollDelta::Pixels(point(px(0.), away)), cx);
            }
            window.click(id, cx);
        });
    }

    pub fn point_at(&mut self, window: AnyWindowHandle, label: &str) {
        self.point_at_one(window, |window| window.find_by_label(label));
    }

    pub fn point_at_menu_item(&mut self, window: AnyWindowHandle, name: &str) {
        self.point_at_one(window, |window| menu_item(window, name).expect("選單項目"));
    }

    fn point_at_one(
        &mut self,
        window: AnyWindowHandle,
        find: impl FnOnce(&Window) -> ElementSnapshot,
    ) {
        self.step(window, |window, cx| {
            let position = find(window).bounds().center();
            let moved = MouseMoveEvent {
                position,
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
        });
    }

    pub fn click_label(&mut self, window: AnyWindowHandle, label: &str) {
        self.point_at(window, label);
        self.click_found(window, |window| window.find_by_label(label));
    }

    pub fn click_menu_item(&mut self, window: AnyWindowHandle, name: &str) {
        self.point_at_menu_item(window, name);
        self.click_found(window, |window| menu_item(window, name).expect("選單項目"));
    }

    fn click_found(
        &mut self,
        window: AnyWindowHandle,
        find: impl FnOnce(&Window) -> ElementSnapshot,
    ) {
        self.step(window, |window, cx| {
            let found = find(window);
            let id = found.path().last().expect("元件有識別碼").clone();
            let mut around = found.path().iter().rev();
            match around.find(|part| matches!(part, ElementId::View(_))) {
                Some(view) => window.within(view.clone()).click(id, cx),
                None => window.click(id, cx),
            }
        });
    }

    pub fn right_click_label(&mut self, window: AnyWindowHandle, label: &str) {
        self.step(window, |window, cx| {
            let found = window.find_by_label(label);
            let id = found.path().last().expect("元件有識別碼").clone();
            window.right_click(id, cx);
        });
    }

    pub fn pick(&mut self, window: AnyWindowHandle, wanted: &str) {
        if self.system == System::Mac {
            self.panels.pick(wanted);
            self.settle();
        } else if self.step(window, |window, _| menu_item(window, wanted).is_some()) {
            self.click_menu_item(window, wanted);
        } else {
            self.click_label(window, wanted);
        }
    }

    pub fn answer(&mut self, window: AnyWindowHandle, yes: bool) {
        if self.system == System::Mac {
            self.panels.answer(yes);
            self.settle();
        } else {
            self.click(window, if yes { "ok" } else { "cancel" });
        }
    }

    pub fn answer_among_three(&mut self, window: AnyWindowHandle, wanted: Answer) {
        if self.system == System::Mac {
            self.panels.choose(wanted);
            self.settle();
        } else {
            let id = match wanted {
                Answer::Yes => "ok",
                Answer::Other => "other",
                Answer::No => "cancel",
            };
            self.click(window, id);
        }
    }

    pub fn is_asked(&mut self, window: AnyWindowHandle, text: &str) -> bool {
        match self.panels.question() {
            Some(asked) => asked.title == text || asked.told == text,
            None => self.shows(window, text),
        }
    }

    pub fn needs(&mut self, window: AnyWindowHandle, needs: DisplayNeeds) {
        self.needs.set(needs);
        self.leave(window);
        self.come_back(window);
    }

    pub fn leave(&mut self, window: AnyWindowHandle) {
        VisualTestContext::from_window(window, self.cx).deactivate_window();
        self.settle();
    }

    pub fn come_back(&mut self, window: AnyWindowHandle) {
        self.step(window, |window, _| window.activate_window());
    }

    pub fn has(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
        self.step(window, |window, _| window.try_find(id).is_some())
    }

    pub fn has_edge(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
        self.step(window, |window, _| {
            let shown = window.find(id).bounds().scale(window.scale_factor());
            let quads = window.painted_quads().into_iter();
            let mut same = quads.filter(|quad| {
                let (from, to) = (quad.bounds.origin - shown.origin, quad.bounds.size);
                let wide = (to.width - shown.size.width).0.abs();
                let high = (to.height - shown.size.height).0.abs();
                from.x.0.abs() < 1. && from.y.0.abs() < 1. && wide < 1. && high < 1.
            });
            same.any(|quad| quad.border_widths.left.0 > 0. && quad.border_color.a > 0.)
        })
    }

    pub fn looks_the_same(&mut self, window: AnyWindowHandle, one: &str, other: &str) -> bool {
        self.fill(window, one) == self.fill(window, other)
    }

    pub fn is_see_through(&mut self, window: AnyWindowHandle, id: &str) -> bool {
        let fill = self.fill(window, id).as_solid().expect("單一顏色");
        fill.a < 1.
    }

    pub fn is_painted(&mut self, window: AnyWindowHandle, id: &str, wanted: u32) -> bool {
        let fill = self.fill(window, id).as_solid().expect("單一顏色");
        let fill = fill.to_rgb();
        let parts = [fill.r, fill.g, fill.b].map(|part| (part * 255.).round() as u32);
        fill.a == 1. && parts == [wanted >> 16, (wanted >> 8) & 0xFF, wanted & 0xFF]
    }

    pub fn is_filled(&mut self, window: AnyWindowHandle, id: &str) -> bool {
        self.step(window, |window, _| {
            let shown = window.find(id.to_owned()).bounds();
            let shown = shown.scale(window.scale_factor());
            let mut quads = window.painted_quads().into_iter();
            quads.any(|quad| quad.bounds == shown && !quad.background.is_transparent())
        })
    }

    fn fill(&mut self, window: AnyWindowHandle, id: &str) -> Background {
        self.step(window, |window, _| {
            let shown = window.find(id.to_owned()).bounds();
            let shown = shown.scale(window.scale_factor());
            let quads = window.painted_quads().into_iter();
            let mut same = quads.filter(|quad| quad.bounds == shown);
            same.next().expect("有底色").background
        })
    }

    pub fn press(&mut self, keys: &str) {
        let window = self.other_window().unwrap_or(self.main);
        self.press_in(window, keys);
    }

    pub fn press_in(&mut self, window: AnyWindowHandle, keys: &str) {
        self.step(window, |window, _| window.activate_window());
        self.cx.simulate_keystrokes(window, keys);
        self.settle();
    }

    pub fn find(&mut self, window: AnyWindowHandle, id: impl Into<ElementId>) -> ElementSnapshot {
        self.step(window, |window, _| window.find(id))
    }

    pub fn look_up(&mut self, label: &str) -> ElementSnapshot {
        let main = self.main;
        self.step(main, |window, _| window.find_by_label(label))
    }

    pub fn shows(&mut self, window: AnyWindowHandle, label: &str) -> bool {
        self.step(window, |window, _| {
            window.try_find_by_label(label).is_some()
        })
    }

    pub fn read_by_screen_reader(&mut self, window: AnyWindowHandle) -> Vec<String> {
        VisualTestContext::from_window(window, self.cx).simulate_accessibility_activation();
        let tree = self.step(window, |window, _| window.debug_a11y_tree_json());
        let tree: Value = serde_json::from_str(&tree.expect("無障礙樹")).expect("無障礙樹");
        let mut labels = Vec::new();
        let mut waiting = vec![&tree["root"]];
        while let Some(id) = waiting.pop() {
            let node = &tree["nodes"][id.as_str().expect("節點編號")];
            labels.extend(node["aria"]["label"].as_str().map(str::to_owned));
            let children = node["children"].as_array().into_iter().flatten();
            waiting.extend(children.rev());
        }
        labels
    }

    pub fn lines_read_in(&mut self, window: AnyWindowHandle, label: &str) -> Vec<String> {
        VisualTestContext::from_window(window, self.cx).simulate_accessibility_activation();
        let tree = self.step(window, |window, _| window.debug_a11y_tree_json());
        let tree: Value = serde_json::from_str(&tree.expect("無障礙樹")).expect("無障礙樹");
        let nodes = tree["nodes"].as_object().expect("節點");
        let place = nodes.values().find(|node| node["aria"]["label"] == label);
        let children = place.expect("有這個名稱")["children"].as_array();
        let children = children.into_iter().flatten();
        let children = children.map(|id| &nodes[id.as_str().expect("節點編號")]["aria"]);
        let runs = children.filter(|aria| aria["role"] == "TextRun");
        let text: String = runs.filter_map(|aria| aria["value"].as_str()).collect();
        text.lines().map(str::to_owned).collect()
    }

    pub fn times_read(&mut self, window: AnyWindowHandle, wanted: &str) -> usize {
        let read = self.read_by_screen_reader(window);
        read.iter().filter(|label| *label == wanted).count()
    }

    fn menu_item(&mut self, wanted: &str) -> Option<(Box<dyn gpui_kit::Action>, bool)> {
        self.cx.run_until_parked();
        let menus = self.cx.update(|cx| cx.get_menus()).expect("選單列");
        let mut waiting = VecDeque::from(menus);
        while let Some(menu) = waiting.pop_front() {
            for item in menu.items {
                match item {
                    OwnedMenuItem::Action {
                        name,
                        action,
                        disabled,
                        ..
                    } if name == wanted => return Some((action, !disabled)),
                    OwnedMenuItem::Submenu(menu) => waiting.push_back(menu),
                    _ => {}
                }
            }
        }
        None
    }

    pub fn is_in_menus(&mut self, wanted: &str) -> bool {
        self.menu_item(wanted).is_some()
    }

    pub fn can_choose(&mut self, wanted: &str) -> bool {
        let (action, enabled) = self.menu_item(wanted).expect("選單項目");
        enabled && self.cx.update(|cx| cx.is_action_available(&*action))
    }

    pub fn choose_in(&mut self, menu: &str, wanted: &str) {
        let menus = self.cx.update(|cx| cx.get_menus()).expect("選單列");
        let items = menus.into_iter().flat_map(|menu| menu.items);
        let inside = items.filter_map(|item| match item {
            OwnedMenuItem::Submenu(inside) if inside.name == menu => Some(inside.items),
            _ => None,
        });
        let action = inside.flatten().find_map(|item| match item {
            OwnedMenuItem::Action {
                name,
                action,
                disabled: false,
                ..
            } if name == wanted => Some(action),
            _ => None,
        });
        let action = action.expect("選單項目");
        self.cx.update(|cx| cx.dispatch_action(&*action));
        self.settle();
    }

    pub fn choose(&mut self, wanted: &str) {
        assert!(self.can_choose(wanted), "{wanted} 不能用");
        let (action, _) = self.menu_item(wanted).expect("選單項目");
        self.cx.update(|cx| cx.dispatch_action(&*action));
        self.settle();
    }
}
