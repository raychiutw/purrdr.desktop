use std::time::Duration;

use gpui_kit::{App, ClipboardItem, Global, Task};

const STAYS: Duration = Duration::from_mins(2);

pub struct CopiedCode {
    code: String,
    _clearing: Task<()>,
}

#[derive(Default)]
pub struct OnClipboard(Option<CopiedCode>);

impl Global for OnClipboard {}

pub fn copy(code: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(code.to_owned()));
    let stayed = cx.background_executor().timer(STAYS);
    let clearing = cx.spawn(async move |cx| {
        stayed.await;
        cx.update(clear);
    });
    cx.set_global(OnClipboard(Some(CopiedCode {
        code: code.to_owned(),
        _clearing: clearing,
    })));
}

pub fn clear(cx: &mut App) {
    if !cx.has_global::<OnClipboard>() {
        return;
    }
    let Some(copied) = cx.global_mut::<OnClipboard>().0.take() else {
        return;
    };
    let now = cx.read_from_clipboard().and_then(|item| item.text());
    if now.as_deref() == Some(&copied.code) {
        cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
    }
}

pub fn is_copied(code: &str, cx: &App) -> bool {
    let copied = cx.try_global::<OnClipboard>();
    let copied = copied.and_then(|copied| copied.0.as_ref());
    copied.is_some_and(|copied| copied.code == code)
}
