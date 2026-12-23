use gpui_kit::TestAppContext;
use gpui_kit::base::Root;
use gpui_kit::prelude::*;
use gpui_kit::test::TestWindowExt;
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
fn tabs_switch_between_the_input_box_and_the_long_chat(cx: &mut TestAppContext) {
    cx.update(app::init);
    let window = cx.add_window(|window, cx| {
        let app = cx.new(|cx| ValidationApp::new(window, cx));
        Root::new(app, window, cx)
    });
    let mut shows = |click: Option<usize>, id: &'static str| {
        cx.update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            if let Some(tab) = click {
                window.within("pages").click(tab, cx);
                window.render_frame(cx);
            }
            window.try_find(id).is_some()
        })
        .expect("視窗仍開著")
    };
    assert!(!shows(None, "long-chat-list"));
    assert!(shows(Some(1), "long-chat-list"));
    assert!(!shows(Some(0), "long-chat-list"));
}
