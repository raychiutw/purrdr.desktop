use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, ObjectFit, Role, SharedString, Window, div, img};
use purrdr_desktop_core::{
    FileTrouble, HostFile, HostPath, HostPicture, LARGEST_FILE, OutsidePicture, Text, Token,
    told_file_size,
};

use crate::controls::{ButtonLook as _, edged};
use crate::parts::{Command, UPDATE, Words, labelled, small_note};
use crate::pictures::Look;
use crate::system::habits;
use crate::{layout, theme};

pub type OnPicture = std::rc::Rc<dyn Fn(&HostPath, PictureAct, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PictureAct {
    View,
    TryAgain,
}

pub fn told(picture: &HostPicture, file: &HostPath) -> String {
    match picture.told.as_str() {
        "" => file.name().to_owned(),
        told => told.to_owned(),
    }
}

pub fn agent_picture(
    id: &SharedString,
    picture: &HostPicture,
    file: &HostPath,
    look: &Look,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let label = words.about(Text::PictureNamed, &told(picture, file));
    let quiet = cx.theme().muted_foreground;
    let header = h_flex()
        .gap(layout::GAP)
        .px(layout::TIGHT_GAP)
        .child(Icon::new(MoreIcons::Image).small().text_color(quiet))
        .child(
            div()
                .flex_none()
                .text_color(quiet)
                .child(words.get(Text::Image)),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(file.name().to_owned())),
        );
    labelled(id.clone(), Role::Group, label.into())
        .flex()
        .flex_col()
        .flex_none()
        .w(layout::PICTURE.width)
        .max_w_full()
        .p(layout::GAP)
        .gap(layout::GAP)
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .child(header)
        .child(
            preview(id, picture, file, look, on, words, cx)
                .w_full()
                .h(layout::PICTURE.height)
                .rounded(layout::CONTROL_RADIUS)
                .bg(theme::color(Token::Page, cx))
                .border_1()
                .border_color(cx.theme().border),
        )
        .into_any_element()
}

pub fn my_picture(
    id: &SharedString,
    picture: &HostPicture,
    file: &HostPath,
    look: &Look,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let label = words.about(Text::PictureNamed, &told(picture, file));
    let shown = preview(id, picture, file, look, on, words, cx)
        .size_full()
        .overflow_hidden()
        .rounded(layout::BUBBLE_RADIUS)
        .bg(theme::color(Token::SurfaceRaised, cx));
    labelled(id.clone(), Role::Group, label.into())
        .flex_none()
        .w(layout::MY_PICTURE.width)
        .h(layout::MY_PICTURE.height)
        .max_w_full()
        .child(edged(shown, cx))
        .into_any_element()
}

fn preview(
    id: &SharedString,
    picture: &HostPicture,
    file: &HostPath,
    look: &Look,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> Div {
    let place = v_flex()
        .items_center()
        .justify_center()
        .text_center()
        .gap(layout::GAP);
    match look {
        Look::Drawn(shown) => {
            let (opened, on) = (file.clone(), on.clone());
            let name = told(picture, file);
            place.child(
                Button::new(SharedString::from(format!("{id}-open")))
                    .size_full()
                    .p(layout::TIGHT_GAP)
                    .rounded(layout::CONTROL_RADIUS)
                    .bg(gpui_kit::transparent_black())
                    .accessibility_label(words.about(Text::OpenPicture, &name))
                    .child(
                        img(shown.clone())
                            .size_full()
                            .object_fit(ObjectFit::ScaleDown),
                    )
                    .on_click(move |_, window, cx| on(&opened, PictureAct::View, window, cx)),
            )
        }
        Look::Loading(known) => place.px(layout::GAP).child(loading(id, known, words, cx)),
        Look::Failed(trouble) => place
            .px(layout::GAP)
            .child(failed(id, file, *trouble, on, words, cx)),
    }
}

fn loading(
    id: &SharedString,
    known: &Option<HostFile>,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let uses_quota = known.as_ref().is_some_and(HostFile::picture_uses_quota);
    let size = known.as_ref().and_then(|known| known.size);
    let mut told = words.get(Text::LoadingPicture).to_owned();
    if let Some(size) = size.filter(|_| uses_quota) {
        told = format!("{told} · {}", told_file_size(size));
    }
    let quota = uses_quota.then(|| words.get(Text::UsesQuotaOverRelay));
    let label = [Some(told.as_str()), quota];
    let label = label.into_iter().flatten().collect::<Vec<_>>().join(". ");
    let quiet = cx.theme().muted_foreground;
    labelled(
        SharedString::from(format!("{id}-loading")),
        Role::Status,
        label.into(),
    )
    .flex()
    .flex_col()
    .items_center()
    .gap(layout::GAP)
    .text_size(layout::LAST_MESSAGE_TEXT)
    .text_color(quiet)
    .child(
        h_flex()
            .gap(layout::GAP)
            .child(Spinner::new().xsmall().color(quiet))
            .child(SharedString::from(told)),
    )
    .children(quota)
}

pub fn told_trouble(trouble: FileTrouble, words: &Words) -> String {
    if let FileTrouble::TooLarge { size: Some(size) } = trouble {
        return words
            .get(Text::TooLargeToPreviewAt)
            .replace("{size}", &told_file_size(size))
            .replace("{limit}", &told_file_size(LARGEST_FILE));
    }
    let text = match trouble {
        FileTrouble::Missing => Text::FileIsGone,
        FileTrouble::NotAFile => Text::NotAFile,
        FileTrouble::NotAllowed => Text::FileNotAllowed,
        FileTrouble::TooLarge { .. } => Text::TooLargeToPreview,
        FileTrouble::HostTooOld => Text::UpdateToSeePictures,
        FileTrouble::Changed
        | FileTrouble::LostConnection
        | FileTrouble::Unreadable
        | FileTrouble::IsProgram
        | FileTrouble::NotRecognized
        | FileTrouble::NotText
        | FileTrouble::TooLargeToCopy
        | FileTrouble::TooLargeToSend { .. }
        | FileTrouble::UsesQuota
        | FileTrouble::NotSaved => Text::PictureNotLoaded,
    };
    words
        .get(text)
        .replace("{size}", &told_file_size(LARGEST_FILE))
}

fn failed(
    id: &SharedString,
    file: &HostPath,
    trouble: FileTrouble,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> Div {
    let text = told_trouble(trouble, words);
    let next = match trouble {
        FileTrouble::HostTooOld => {
            let command = SharedString::from(format!("{id}-update"));
            Some(Command::new(command, UPDATE, words).into_any_element())
        }
        _ if trouble.stays() => None,
        _ => {
            let (again, on) = (file.clone(), on.clone());
            let button = Button::new(SharedString::from(format!("{id}-again")))
                .plain(cx)
                .small()
                .label(words.get(Text::TryAgain))
                .on_click(move |_, window, cx| on(&again, PictureAct::TryAgain, window, cx));
            Some(button.into_any_element())
        }
    };
    v_flex()
        .w_full()
        .items_center()
        .gap(layout::GAP)
        .child(small_note(&text, cx))
        .children(next)
}

pub fn not_kept(id: &SharedString, name: &str, icon: Icon, words: &Words, cx: &App) -> AnyElement {
    let name = match name {
        "" => words.get(Text::Image),
        name => name,
    };
    let told = words.get(Text::NotAvailableOffline);
    let id = SharedString::from(format!("{id}-not-kept"));
    labelled(id, Role::Group, format!("{name}, {told}").into())
        .flex()
        .flex_none()
        .items_center()
        .gap(layout::WIDE_GAP)
        .w(layout::NOT_KEPT_WIDTH)
        .max_w_full()
        .h(layout::ATTACHED_HEIGHT)
        .px(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .child(
            icon.flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .child(SharedString::from(name.to_owned())),
                )
                .child(small_note(told, cx)),
        )
        .into_any_element()
}

pub fn outside_picture(
    id: &SharedString,
    picture: &OutsidePicture,
    words: &Words,
    cx: &App,
) -> AnyElement {
    let (title, told) = match picture.told.as_str() {
        "" => (
            words.get(Text::PictureWithoutWords),
            Text::OutsidePictureWhy,
        ),
        told => (told, Text::OutsidePicture),
    };
    let (title, told) = (title.to_owned(), words.get(told));
    let label = format!("{title}, {told}");
    let quiet = cx.theme().muted_foreground;
    labelled(id.clone(), Role::Group, label.into())
        .flex()
        .items_center()
        .gap(layout::WIDE_GAP)
        .max_w(layout::SAID_WIDTH)
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .child(Icon::new(IconName::Globe).small().text_color(quiet))
        .child(
            v_flex().min_w_0().child(SharedString::from(title)).child(
                div()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(told),
            ),
        )
        .into_any_element()
}
