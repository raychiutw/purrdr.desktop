use std::path::PathBuf;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, Focusable, KeyBinding, TitlebarOptions, Window, WindowBounds,
    WindowOptions, actions, div, px, size,
};

use crate::{
    build_info,
    input_check::InputCheck,
    long_chat::LongChat,
    terminal_check::{self, TerminalCheck},
};

const TITLE: &str = "Purrdr 桌面版驗證程式";

#[cfg(target_os = "macos")]
const QUIT_KEY: &str = "cmd-q";
#[cfg(not(target_os = "macos"))]
const QUIT_KEY: &str = "ctrl-q";

const REPORT_ARGUMENT: &str = "--long-chat-report";

actions!(validation, [Quit]);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Input,
    LongChat,
    Terminal,
}

impl Page {
    const ALL: [Self; 3] = [Self::Input, Self::LongChat, Self::Terminal];

    fn title(self) -> &'static str {
        match self {
            Self::Input => "輸入框",
            Self::LongChat => "長對話",
            Self::Terminal => "終端機",
        }
    }
}

pub struct ValidationApp {
    page: Page,
    input_check: Entity<InputCheck>,
    long_chat: Option<Entity<LongChat>>,
    terminal_check: Entity<TerminalCheck>,
}

impl ValidationApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            page: Page::Input,
            input_check: cx.new(|cx| InputCheck::new(window, cx)),
            long_chat: None,
            terminal_check: cx.new(|cx| TerminalCheck::new(window, cx)),
        }
    }

    pub fn input_check(&self) -> &Entity<InputCheck> {
        &self.input_check
    }

    pub fn terminal_check(&self) -> &Entity<TerminalCheck> {
        &self.terminal_check
    }

    fn open_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.page = page;
        self.terminal_check
            .update(cx, |terminal, cx| terminal.cancel_composition(cx));
        window.blur(cx);
        cx.on_next_frame(window, |_, window, cx| {
            cx.on_next_frame(window, |this, window, cx| {
                if window.focused(cx).is_none() {
                    this.focus_page(window, cx);
                }
            });
        });
        cx.notify();
    }

    fn focus_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.page {
            Page::Input => {
                let composer = self.input_check.read(cx).composer().clone();
                composer.update(cx, |composer, cx| composer.focus(window, cx));
            }
            Page::LongChat => {}
            Page::Terminal => self.terminal_check.focus_handle(cx).focus(window, cx),
        }
    }

    fn long_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<LongChat> {
        self.long_chat
            .get_or_insert_with(|| cx.new(|cx| LongChat::new(window, cx)))
            .clone()
    }

    fn report_long_chat(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.open_page(Page::LongChat, window, cx);
        let report = self
            .long_chat(window, cx)
            .update(cx, |chat, cx| chat.write_report(path, window, cx));
        cx.spawn(async move |_, cx| {
            if let Err(error) = report.await {
                eprintln!("寫不出結果:{error}");
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    }
}

impl Render for ValidationApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            Page::Input => self.input_check.clone().into_any_element(),
            Page::LongChat => self.long_chat(window, cx).into_any_element(),
            Page::Terminal => self.terminal_check.clone().into_any_element(),
        };
        let selected = Page::ALL.iter().position(|page| *page == self.page);
        let tabs = TabBar::new("pages")
            .children(Page::ALL.map(|page| Tab::new().label(page.title())))
            .selected_index(selected.unwrap_or_default())
            .on_click(cx.listener(|this, index: &usize, window, cx| {
                this.open_page(Page::ALL[*index], window, cx);
            }));
        let environment = build_info::environment(cx.compositor_name(), window.scale_factor());
        let theme = cx.theme();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_lg().child(TITLE))
                    .child("只用來驗證 GPUI,不是正式程式。不連線,內容關掉就消失。")
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(build_info::versions())
                            .child(environment),
                    ),
            )
            .child(tabs)
            .child(div().flex_1().min_h_0().child(page))
    }
}

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
    terminal_check::init(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.bind_keys([KeyBinding::new(QUIT_KEY, Quit, None)]);
}

pub fn run() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = window_options(cx);
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| {
                    let mut app = ValidationApp::new(window, cx);
                    if let Some(path) = report_path() {
                        app.report_long_chat(path, window, cx);
                    }
                    app
                })
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

fn report_path() -> Option<PathBuf> {
    let mut arguments = std::env::args_os().skip_while(|argument| argument != REPORT_ARGUMENT);
    arguments.next()?;
    arguments.next().map(PathBuf::from)
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(820.), px(680.)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(TITLE.into()),
            ..Default::default()
        }),
        window_min_size: Some(size(px(480.), px(420.))),
        ..Default::default()
    }
}
