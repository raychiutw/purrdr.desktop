use gpui_kit::TestAppContext;
use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use purrdr_desktop_validation::app::{self, ValidationApp};

#[gpui_kit::test]
fn the_app_starts_and_draws_its_window(cx: &mut TestAppContext) {
    cx.update(app::init);
    let window = cx.add_window(|window, cx| {
        let app = cx.new(|cx| ValidationApp::new(window, cx));
        Root::new(app, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
        .expect("視窗仍開著");
}

#[gpui_kit::test]
fn the_terminal_page_takes_the_keyboard_when_opened(cx: &mut TestAppContext) {
    cx.update(app::init);
    let window = cx.add_window(|window, cx| {
        let app = cx.new(|cx| ValidationApp::new(window, cx));
        Root::new(app, window, cx)
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.activate_window();
        window.render_frame(cx);
        assert!(window.try_find_by_label("終端機畫面").is_none());
        let tab = window.find_by_label("終端機").bounds().center();
        window.drag(tab, tab, cx);
        window.render_frame(cx);
        assert_eq!(window.find_by_label("終端機畫面").focused(), Some(true));
        assert!(window.try_find_by_label("訊息輸入框").is_none());

        let tab = window.find_by_label("輸入框").bounds().center();
        window.drag(tab, tab, cx);
        window.render_frame(cx);
        assert!(window.try_find_by_label("終端機畫面").is_none());
        window.find_by_label("訊息輸入框");
    })
    .expect("視窗仍開著");
}
