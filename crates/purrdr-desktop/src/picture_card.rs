use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::Button;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Div, ObjectFit, Role, SharedString, Window, div, img};
use purrdr_desktop_core::{
    FileAct, FileStage, FileTrouble, HostFile, HostPath, HostPicture, LARGEST_FILE, OutsidePicture,
    PictureSource, Text, Token, told_file_size,
};

use crate::controls::{ButtonLook as _, edged};
use crate::conversation_view::marked;
use crate::file_card;
use crate::find_bar::HitMark;
use crate::parts::{Command, UPDATE, Words, labelled, small_note, small_status};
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

pub fn came_from(source: PictureSource) -> Text {
    match source {
        PictureSource::Read => Text::PictureRead,
        PictureSource::Captured => Text::PictureCaptured,
        PictureSource::Generated => Text::PictureGenerated,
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
    let kind = picture.source.map_or(Text::Image, came_from);
    let named = match picture.source {
        Some(PictureSource::Read) => Text::PictureReadNamed,
        Some(PictureSource::Captured) => Text::PictureCapturedNamed,
        Some(PictureSource::Generated) => Text::PictureGeneratedNamed,
        None => Text::PictureNamed,
    };
    let label = words.about(named, &told(picture, file));
    let is_too_large = matches!(look, Look::TooLarge(_));
    let quiet = cx.theme().muted_foreground;
    let header = h_flex()
        .gap(layout::GAP)
        .px(layout::TIGHT_GAP)
        .child(Icon::new(MoreIcons::Image).small().text_color(quiet))
        .child(div().flex_none().text_color(quiet).child(words.get(kind)))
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
                .map(|shown| match is_too_large {
                    true => shown.min_h(layout::PICTURE.height).py(layout::GAP),
                    false => shown.h(layout::PICTURE.height),
                })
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
        .map(|shown| match look {
            Look::TooLarge(_) => shown
                .w_full()
                .min_h(layout::MY_PICTURE.height)
                .py(layout::GAP),
            _ => shown.size_full(),
        })
        .overflow_hidden()
        .rounded(layout::BUBBLE_RADIUS)
        .bg(theme::color(Token::SurfaceRaised, cx));
    labelled(id.clone(), Role::Group, label.into())
        .flex_none()
        .w(layout::MY_PICTURE.width)
        .map(|shown| match look {
            Look::TooLarge(_) => shown.min_h(layout::MY_PICTURE.height),
            _ => shown.h(layout::MY_PICTURE.height),
        })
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
        Look::TooLarge(known) => place
            .px(layout::GAP)
            .child(too_large(id, file, known, on, words, cx)),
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
            .replace("{size}", &told_file_size(size));
    }
    let text = match trouble {
        FileTrouble::Missing => Text::FileIsGone,
        FileTrouble::NotAFile => Text::NotAFile,
        FileTrouble::NotAllowed => Text::FileNotAllowed,
        FileTrouble::TooLarge { .. } => Text::TooLargeToPreview,
        FileTrouble::HostTooOld => Text::UpdateToSeePictures,
        FileTrouble::UnusableName => Text::UnusableNameHere,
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

pub fn told_too_large(known: &HostFile, words: &Words, cx: &App) -> Vec<String> {
    let size = known.too_large.and_then(|too_large| too_large.size);
    let preview = told_trouble(FileTrouble::TooLarge { size }, words);
    let limit = known.is_over_the_limit_to_save();
    let came_of_it = match &known.stage {
        FileStage::Reading(_) => file_card::progress(known, words).map(|(_, told)| told),
        FileStage::Saved => Some(words.get(Text::FileSaved).to_owned()),
        FileStage::Failed(FileTrouble::TooLarge { .. }) => None,
        FileStage::Failed(_) => file_card::trouble(known, words, cx),
        _ => None,
    };
    let limit = limit.map(|limit| file_card::over_the_limit(known, limit, words));
    let unknown = known
        .cannot_tell_if_saved()
        .then(|| words.get(Text::CannotTellIfSaved).to_owned());
    [Some(preview), came_of_it.or(limit).or(unknown)]
        .into_iter()
        .flatten()
        .collect()
}

fn too_large(
    id: &SharedString,
    file: &HostPath,
    known: &HostFile,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> Div {
    let is_saving = known.is_busy();
    let told = told_too_large(known, words, cx);
    let told = told.iter().enumerate().map(|(place, told)| match place {
        0 => small_note(told, cx).into_any_element(),
        _ if is_saving => small_note(told, cx).into_any_element(),
        _ => small_status(told, cx).into_any_element(),
    });
    let share = file_card::progress(known, words).map(|(share, _)| share);
    let cancel = is_saving.then(|| {
        let file = file.clone();
        Button::new(SharedString::from(format!("{id}-cancel")))
            .plain(cx)
            .small()
            .label(words.get(Text::Cancel))
            .on_click(move |_, window, cx| {
                file_card::ask_then(&file, FileAct::Cancel, window, cx);
            })
    });
    let save = (!is_saving && known.saves_too_large())
        .then(|| file_card::save_button(id, file, words, cx));
    let again = known
        .cannot_tell_if_saved()
        .then(|| try_again(id, file, on, words, cx));
    v_flex()
        .w_full()
        .items_center()
        .gap(layout::GAP)
        .children(told)
        .children(share.map(|share| file_card::bar(share, cx)))
        .children(cancel)
        .children(save)
        .children(again)
}

fn try_again(
    id: &SharedString,
    file: &HostPath,
    on: &OnPicture,
    words: &Words,
    cx: &App,
) -> Button {
    let (again, on) = (file.clone(), on.clone());
    Button::new(SharedString::from(format!("{id}-again")))
        .plain(cx)
        .small()
        .label(words.get(Text::TryAgain))
        .on_click(move |_, window, cx| on(&again, PictureAct::TryAgain, window, cx))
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
        _ => Some(try_again(id, file, on, words, cx).into_any_element()),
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
    marks: &[HitMark],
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
    let title = SelectableText::new(SharedString::from(format!("{id}-title")), title);
    let marks = if picture.told.is_empty() { &[] } else { marks };
    let title = marked(title.in_paint_order(), Vec::new(), marks, false, cx);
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
            v_flex().min_w_0().child(title).child(
                div()
                    .text_size(layout::SMALL_TEXT)
                    .text_color(quiet)
                    .child(told),
            ),
        )
        .into_any_element()
}
