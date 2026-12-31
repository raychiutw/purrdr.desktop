use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Window};
use purrdr_desktop_core::Text;

use crate::controls::ButtonLook as _;
use crate::dialogs::OpensDialogs as _;
use crate::layout;
use crate::parts::{Words, heading, note};
use crate::quote_view::Replying;

const LEAST_LINES: usize = 4;
const MOST_LINES: usize = 10;

struct PartForm {
    replying: Replying,
    message: Entity<TextareaState>,
    words: Words,
    dialog: Option<DialogId>,
}

pub fn choose_part(replying: Replying, words: Words, window: &mut Window, cx: &mut App) {
    let Some(text) = replying.message(cx) else {
        return;
    };
    let message = cx.new(|cx| TextareaState::new(window, cx).auto_grow(LEAST_LINES, MOST_LINES));
    message.update(cx, |message, cx| {
        message.set_value(text, window, cx);
        message.set_selected_range(0..0, cx);
    });
    let form = cx.new(|cx| {
        cx.observe(&message, |_, _, cx| cx.notify()).detach();
        cx.observe(replying.desktop(), |_, _, cx| cx.notify())
            .detach();
        PartForm {
            replying,
            message: message.clone(),
            words,
            dialog: None,
        }
    });
    let shown = form.clone();
    let dialog = window.show_dialog(cx, move |dialog, _, _| {
        let form = shown.clone();
        dialog
            .w(layout::EDIT_WIDTH)
            .centered()
            .close_button(false)
            .overlay_closable(false)
            .on_ok(move |_, window, cx| {
                form.update(cx, |form, cx| form.reply(window, cx));
                false
            })
            .child(shown.clone())
    });
    form.update(cx, |form, _| form.dialog = Some(dialog));
    message.update(cx, |message, cx| message.focus(window, cx));
}

impl PartForm {
    fn selected(&self, cx: &App) -> Option<String> {
        let message = self.message.read(cx);
        let text = message.value();
        let selected = text.get(message.selected_range())?;
        (!selected.trim().is_empty()).then(|| selected.to_owned())
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    fn reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some()
            && self.replying.may_reply(cx)
            && let Some(text) = self.selected(cx)
        {
            self.close(window, cx);
            self.replying.quote(text, window, cx);
        }
    }
}

impl Render for PartForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.words;
        let may_reply = self.replying.may_reply(cx);
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(words.get(Text::ReplyToPart), layout::BODY_TEXT))
            .child(note(words.get(Text::ReplyToPartTold), cx))
            .child(
                Textarea::new(&self.message)
                    .readonly(true)
                    .aria_label(words.get(Text::MessageText)),
            )
            .children((!may_reply).then(|| note(words.get(Text::CannotReplyNow), cx)))
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .child(
                        Button::new("cancel-quote-part")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    )
                    .child(
                        Button::new("quote-part")
                            .main(cx)
                            .label(words.get(Text::Reply))
                            .disabled(!may_reply || self.selected(cx).is_none())
                            .on_click(cx.listener(|this, _, window, cx| this.reply(window, cx))),
                    ),
            )
    }
}
