use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, KeyBinding, TitlebarOptions, Window, WindowBounds, WindowOptions,
    actions, div, px, size,
};

use crate::{build_info, input_check::InputCheck};

const TITLE: &str = "Purrdr 桌面版驗證程式";

#[cfg(target_os = "macos")]
const QUIT_KEY: &str = "cmd-q";
#[cfg(not(target_os = "macos"))]
const QUIT_KEY: &str = "ctrl-q";

actions!(validation, [Quit]);

pub struct ValidationApp {
    input_check: Entity<InputCheck>,
}

impl ValidationApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            input_check: cx.new(|cx| InputCheck::new(window, cx)),
        }
    }
}

impl Render for ValidationApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(div().flex_1().min_h_0().child(self.input_check.clone()))
    }
}

pub fn init(cx: &mut App) {
    gpui_kit::init(cx);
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
                cx.new(|cx| ValidationApp::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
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
