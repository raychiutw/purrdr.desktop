use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, ClickEvent, ClipboardEntry, ClipboardItem, Div, Entity, ExternalPaths, Global,
    Image, ImageFormat, ImageSource, ObjectFit, Pixels, Role, SharedString, Window, div, img, px,
    relative,
};
use purrdr_desktop_core::{
    Action, Attached, AttachmentId, CannotQueue, ChatKey, Desktop, FileContent, ImageKind,
    NotAttached, QuotaToUse, State, Text, ToAttach, Token, UploadStatus, UploadTrouble, Viewer,
    told_file_size,
};

use crate::composer::round;
use crate::controls::ButtonLook as _;
use crate::parts::{Command, UPDATE, Words, heading, labelled, note, small_note, text_button};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{app, layout, theme};

const DROP: &str = "files-to-attach";

#[derive(Default)]
struct Pictures(Vec<(FileContent, Arc<Image>)>);

impl Global for Pictures {}

fn format(kind: ImageKind) -> Option<ImageFormat> {
    match kind {
        ImageKind::Png => Some(ImageFormat::Png),
        ImageKind::Jpeg => Some(ImageFormat::Jpeg),
        ImageKind::Webp => Some(ImageFormat::Webp),
        ImageKind::Heic => None,
    }
}

pub fn is_picture(file: &Attached) -> bool {
    file.kind.and_then(format).is_some()
}

pub fn keep_pictures(desktop: &Entity<Desktop>, cx: &mut App) {
    let state = desktop.read(cx).state();
    let viewers = state.viewers();
    let views = viewers.iter().filter_map(|viewer| state.view(viewer));
    let files = views.flat_map(|view| {
        let sent = view.composer.outgoing.iter().flat_map(|sent| &sent.files);
        view.composer.attaching.items.iter().chain(sent)
    });
    let files: Vec<_> = files.collect();
    let mut known = cx
        .try_global::<Pictures>()
        .map(|pictures| pictures.0.clone())
        .unwrap_or_default();
    let mut kept = Vec::new();
    let is_read = |file: &&Attached| file.status != UploadStatus::Reading;
    for file in files.into_iter().filter(is_read) {
        let Some(format) = file.kind.and_then(format) else {
            continue;
        };
        if kept.iter().any(|(content, _)| *content == file.content) {
            continue;
        }
        let place = known
            .iter()
            .position(|(content, _)| *content == file.content);
        kept.push(match place {
            Some(place) => known.swap_remove(place),
            None => {
                let image = Image::from_bytes(format, file.content.bytes().to_vec());
                (file.content.clone(), Arc::new(image))
            }
        });
    }
    for (_, image) in known {
        if !kept.iter().any(|(_, kept)| kept.id() == image.id()) {
            image.remove_asset(cx);
        }
    }
    cx.set_global(Pictures(kept));
}

fn thumbnail(file: &Attached, cx: &App) -> Option<ImageSource> {
    let mut pictures = cx.try_global::<Pictures>()?.0.iter();
    let (_, image) = pictures.find(|(content, _)| *content == file.content)?;
    Some(ImageSource::Image(image.clone()))
}

pub fn picture(file: &Attached, sent: &SharedString, cx: &App) -> impl IntoElement + use<> {
    let id = SharedString::from(format!("{sent}-picture-{}", u64::from(file.id)));
    labelled(id, Role::Image, SharedString::from(&*file.name))
        .flex_none()
        .w(layout::ATTACHED_IMAGE)
        .h(layout::ATTACHED_HEIGHT)
        .child(framed(file, cx))
}

fn framed(file: &Attached, cx: &App) -> Div {
    let radius = habits(cx).card_radius;
    div()
        .size_full()
        .overflow_hidden()
        .rounded(radius)
        .border_1()
        .border_color(cx.theme().border)
        .children(thumbnail(file, cx).map(|image| {
            img(image)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(radius)
        }))
}

pub fn attach_button(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Button {
    let name = words.asking(Text::AttachFiles, cx);
    let view = state.view(viewer);
    let can_attach = view.is_some_and(|view| view.composer.can_attach());
    let viewer = viewer.clone();
    let fill = if can_attach {
        cx.theme().button_secondary
    } else {
        theme::color(Token::DisabledFill, cx)
    };
    round("attach", fill, Token::Ink, cx)
        .icon(IconName::Plus)
        .accessibility_label(name.clone())
        .tooltip(name)
        .disabled(!can_attach)
        .on_click(move |_, _, cx| {
            let viewer = viewer.clone();
            cx.defer(move |cx| app::attach_files(&viewer, cx));
        })
}

pub fn paste(item: &ClipboardItem, chat: Option<&ChatKey>, name: &str, cx: &mut App) -> bool {
    let Some(chat) = chat else {
        return false;
    };
    let files = item.entries().iter().filter_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(paths) => Some(paths.paths()),
        _ => None,
    });
    let files: Vec<_> = files.flatten().cloned().collect();
    if !files.is_empty() {
        app::apply_later(Action::Attach(chat.clone(), ToAttach::Files(files)), cx);
        return true;
    }
    let has_text = item.text().is_some_and(|text| !text.is_empty());
    let image = item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) => Some(image),
        _ => None,
    });
    let Some(image) = image.filter(|_| !has_text) else {
        return false;
    };
    let pasted = ToAttach::Pasted {
        name: format!("{name}.{}", extension(image.format)),
        content: image.bytes.clone(),
    };
    app::apply_later(Action::Attach(chat.clone(), pasted), cx);
    true
}

fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Ico => "ico",
        ImageFormat::Pnm => "pnm",
    }
}

pub fn attached(
    state: &State,
    viewer: &Viewer,
    room: Pixels,
    shows_all: bool,
    show_all: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let items = &state.view(viewer)?.composer.attaching.items;
    let chat = &state.chat_in(viewer)?.key;
    if items.is_empty() {
        return None;
    }
    let shown = match shows_all {
        true => items.len(),
        false => how_many_fit(items, room),
    };
    let more = items.len() - shown;
    let cards = items[..shown].iter().map(|item| one(chat, item, words, cx));
    let row = h_flex()
        .id("attachments")
        .role(Role::List)
        .aria_label(words.get(Text::AttachFiles).trim_end_matches(['…', '⋯']))
        .test_support()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .gap(layout::ATTACHED_GAP)
        .p(layout::GAP)
        .children(cards)
        .when(more > 0, |row| {
            let label = words.get(Text::MoreAttachments);
            let label = label.replace("{count}", &more.to_string());
            row.child(
                text_button("more-attachments", cx.theme().muted_foreground, cx)
                    .flex_none()
                    .label(label.clone())
                    .accessibility_label(label)
                    .on_click(show_all),
            )
        });
    Some(row.into_any_element())
}

fn how_many_fit(items: &[Attached], room: Pixels) -> usize {
    if room <= px(0.) {
        return items.len();
    }
    let width = |item| match is_picture(item) {
        true => layout::ATTACHED_IMAGE,
        false => layout::ATTACHED_FILE,
    };
    let mut used = px(0.);
    for (place, item) in items.iter().enumerate() {
        used += width(item);
        let is_last = place + 1 == items.len();
        let left_for_more = if is_last {
            px(0.)
        } else {
            layout::ATTACHED_GAP + layout::ATTACHED_MORE
        };
        if used + left_for_more > room {
            return place.max(1);
        }
        used += layout::ATTACHED_GAP;
    }
    items.len()
}

fn one(chat: &ChatKey, item: &Attached, words: &Words, cx: &App) -> AnyElement {
    let name = SharedString::from(&*item.name);
    let label = match item.status {
        UploadStatus::Uploading { percent } => words
            .about(Text::UploadingNamed, &name)
            .replace("{percent}", &percent.to_string()),
        UploadStatus::Reading => format!("{name}, {}", words.get(Text::ReadingFile)),
        UploadStatus::NotUploaded => format!("{name}, {}", words.get(Text::NotUploaded)),
        UploadStatus::Waiting | UploadStatus::Uploaded => {
            format!("{name}, {}", told_file_size(item.size()))
        }
    };
    let place = u64::from(item.id);
    let (content, width) = if is_picture(item) {
        (picture_card(item, words, cx), layout::ATTACHED_IMAGE)
    } else {
        (
            file_card(item, name.clone(), words, cx),
            layout::ATTACHED_FILE,
        )
    };
    labelled(("attachment", place), Role::ListItem, label.into())
        .relative()
        .flex_none()
        .w(width)
        .max_w_full()
        .h(layout::ATTACHED_HEIGHT)
        .child(content)
        .child(remove_button(chat, item.id, &name, words, cx))
        .into_any_element()
}

fn picture_card(item: &Attached, words: &Words, cx: &App) -> Div {
    let has_failed = item.status == UploadStatus::NotUploaded;
    let told = match item.status {
        UploadStatus::Reading => Some((words.get(Text::ReadingFile).to_owned(), None)),
        UploadStatus::Uploading { percent } => Some((format!("{percent}%"), Some(percent))),
        UploadStatus::NotUploaded => Some((words.get(Text::NotUploaded).to_owned(), None)),
        UploadStatus::Waiting | UploadStatus::Uploaded => None,
    };
    let radius = habits(cx).card_radius;
    let (fill, ink) = (theme::color(Token::Ink, cx), theme::color(Token::Page, cx));
    framed(item, cx)
        .relative()
        .when(has_failed, |card| card.border_color(cx.theme().danger))
        .children(told.map(|(told, percent)| {
            v_flex()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .gap(layout::TIGHT_GAP)
                .px(layout::GAP)
                .py(layout::TIGHT_GAP)
                .rounded_b(radius)
                .bg(fill.opacity(0.7))
                .text_size(layout::SMALL_TEXT)
                .text_color(ink)
                .child(told)
                .children(percent.map(|percent| progress(percent, ink, ink.opacity(0.4))))
        }))
}

fn file_card(item: &Attached, name: SharedString, words: &Words, cx: &App) -> Div {
    let has_failed = item.status == UploadStatus::NotUploaded;
    let accent = theme::color(Token::AccentText, cx);
    let (muted, danger) = (cx.theme().muted_foreground, cx.theme().danger);
    let icon = match has_failed {
        true => Icon::new(IconName::TriangleAlert).text_color(danger),
        false => Icon::new(MoreIcons::File).text_color(accent),
    };
    let below = match item.status {
        UploadStatus::Uploading { percent } => h_flex()
            .w_full()
            .gap(layout::GAP)
            .child(progress(percent, accent, cx.theme().border).flex_1())
            .child(
                div()
                    .flex_none()
                    .text_color(muted)
                    .child(format!("{percent}%")),
            ),
        UploadStatus::Reading => div().text_color(muted).child(words.get(Text::ReadingFile)),
        UploadStatus::NotUploaded => div().text_color(danger).child(words.get(Text::NotUploaded)),
        UploadStatus::Waiting | UploadStatus::Uploaded => {
            div().text_color(muted).child(told_file_size(item.size()))
        }
    };
    h_flex()
        .size_full()
        .min_w_0()
        .gap(layout::WIDE_GAP)
        .px(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .border_1()
        .border_color(match has_failed {
            true => danger,
            false => gpui_kit::transparent_black(),
        })
        .bg(cx.theme().group_box)
        .child(icon.flex_none())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().w_full().truncate().child(name))
                .child(below.text_size(layout::SMALL_TEXT)),
        )
}

fn progress(percent: u8, fill: gpui_kit::Hsla, track: gpui_kit::Hsla) -> Div {
    div()
        .w_full()
        .h(layout::PROGRESS_HEIGHT)
        .rounded_full()
        .bg(track)
        .child(
            div()
                .h_full()
                .w(relative(f32::from(percent) / 100.))
                .rounded_full()
                .bg(fill),
        )
}

fn remove_button(
    chat: &ChatKey,
    id: AttachmentId,
    name: &str,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let (chat, label) = (chat.clone(), words.about(Text::RemoveNamed, name));
    let (fill, ink) = (theme::color(Token::Ink, cx), theme::color(Token::Page, cx));
    let button = Button::new(("remove-attachment", u64::from(id)))
        .custom(
            ButtonCustomVariant::new(cx)
                .color(fill)
                .foreground(ink)
                .hover(fill.opacity(0.85))
                .active(fill.opacity(0.7)),
        )
        .xsmall()
        .size(layout::REMOVE_BUTTON)
        .p_0()
        .rounded(layout::REMOVE_BUTTON)
        .icon(IconName::Close)
        .accessibility_label(label.clone())
        .tooltip(label)
        .on_click(move |_, _, cx| {
            app::apply_later(Action::RemoveAttachment(chat.clone(), id), cx);
        });
    div()
        .absolute()
        .top(-layout::GAP)
        .right(-layout::GAP)
        .child(button)
}

pub fn what_went_wrong(
    state: &State,
    viewer: &Viewer,
    words: &Words,
    cx: &App,
) -> Option<AnyElement> {
    let composer = &state.view(viewer)?.composer;
    let attaching = &composer.attaching;
    let chat = state.chat_in(viewer)?.key.clone();
    if let Some(trouble) = attaching.trouble {
        let told = match trouble {
            UploadTrouble::Disconnected => Text::UploadDisconnected,
            UploadTrouble::ChatChanged => Text::UploadChatChanged,
            UploadTrouble::ReadOnly => Text::UploadReadOnly,
            UploadTrouble::HostTooOld => Text::UploadTooOld,
            UploadTrouble::HostBusy => Text::UploadBusy,
            UploadTrouble::HerdrTrouble => Text::UploadHerdr,
            UploadTrouble::UsesQuota => Text::UploadUsesQuota,
            UploadTrouble::Unknown => Text::UploadNotDone,
        };
        let again = Button::new("upload-again")
            .plain(cx)
            .label(words.get(Text::TryAgain))
            .disabled(composer.blocked.is_some())
            .on_click(move |_, _, cx| app::apply_later(Action::Send(chat.clone()), cx));
        let title = words.get(match trouble {
            UploadTrouble::ChatChanged | UploadTrouble::UsesQuota => Text::UploadStopped,
            _ => Text::UploadFailed,
        });
        return Some(told_above(true, title, words.get(told), again, cx));
    }
    let (is_trouble, title, told) = match attaching.not_attached.as_ref()? {
        NotAttached::TooLarge { name, size } => {
            let told = words.get(Text::TooLargeToAttach);
            let told = told.replace("{size}", &told_file_size(*size));
            (true, words.about(Text::NotAdded, name), told)
        }
        NotAttached::Unreadable { name } => {
            let told = words.get(Text::CannotReadFile).to_owned();
            (true, words.about(Text::NotAdded, name), told)
        }
        NotAttached::TooMany { left_out } => {
            let told = match left_out {
                1 => words.get(Text::OneNotAdded).to_owned(),
                count => words
                    .get(Text::OthersNotAdded)
                    .replace("{count}", &count.to_string()),
            };
            (false, words.get(Text::TooManyAttachments).to_owned(), told)
        }
    };
    let got_it = Button::new("dismiss-not-attached")
        .plain(cx)
        .label(words.get(Text::GotIt))
        .on_click(move |_, _, cx| {
            app::apply_later(Action::DismissNotAttached(chat.clone()), cx);
        });
    Some(told_above(is_trouble, &title, &told, got_it, cx))
}

pub fn cannot_wait(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Option<AnyElement> {
    let composer = &state.view(viewer)?.composer;
    if composer.attaching.trouble.is_some() {
        return None;
    }
    let (title, told) = match composer.cannot_queue? {
        CannotQueue::HasAttachments => (Text::AttachmentsCannotQueue, Text::SendWhenConnected),
        CannotQueue::LineIsFull => (Text::LineIsFull, Text::CancelOneToQueue),
    };
    let told = told_beside("cannot-queue", true, words.get(title), words.get(told), cx);
    Some(told.into_any_element())
}

fn told_above(is_trouble: bool, title: &str, told: &str, next: Button, cx: &App) -> AnyElement {
    told_beside("attaching-told", is_trouble, title, told, cx)
        .child(next.flex_none())
        .into_any_element()
}

fn told_beside(
    id: &'static str,
    is_trouble: bool,
    title: &str,
    told: &str,
    cx: &App,
) -> impl ParentElement + Styled + IntoElement {
    let danger = cx.theme().danger;
    let icon = match is_trouble {
        true => Icon::new(IconName::TriangleAlert).text_color(danger),
        false => Icon::new(IconName::Info),
    };
    let heading = div()
        .when(is_trouble, |heading| heading.text_color(danger))
        .child(heading(title, layout::BODY_TEXT));
    labelled(id, Role::Alert, format!("{title}. {told}").into())
        .flex()
        .items_center()
        .w_full()
        .min_w_0()
        .gap(layout::WIDE_GAP)
        .px(layout::GAP)
        .child(icon.flex_none().self_start().mt(layout::TIGHT_GAP))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(heading)
                .child(note(told, cx)),
        )
}

pub fn upload_note(state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Option<AnyElement> {
    let attaching = &state.view(viewer)?.composer.attaching;
    let waits_for = match (attaching.is_uploading, attaching.is_reading) {
        (true, _) => Some(Text::SendsAfterUpload),
        (false, true) => Some(Text::ReadingFiles),
        (false, false) => None,
    };
    if let Some(text) = waits_for {
        let text = words.get(text);
        let told = labelled("upload-note", Role::Status, text.into())
            .w_full()
            .px(layout::GAP)
            .text_size(layout::SMALL_TEXT)
            .text_color(cx.theme().muted_foreground)
            .child(text);
        return Some(told.into_any_element());
    }
    if !attaching.needs_newer_host {
        return None;
    }
    let id = state.chat_in(viewer)?.key.host();
    let host = state.hosts.iter().find(|host| host.id == *id)?;
    let told = v_flex()
        .w_full()
        .gap(layout::GAP)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .items_start()
                .gap(layout::GAP)
                .px(layout::GAP)
                .child(Icon::new(IconName::Info).flex_none().mt(layout::TIGHT_GAP))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(heading(words.get(Text::UpdateToAttach), layout::BODY_TEXT))
                        .child(small_note(
                            &words.about(Text::RunOnNamedHost, &host.name),
                            cx,
                        )),
                ),
        )
        .child(Command::new("update-to-attach", UPDATE, words));
    Some(told.into_any_element())
}

pub fn ask_about_quota(
    quota: &QuotaToUse,
    viewer: Viewer,
    chat: ChatKey,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let told = match &quota.name {
        Some(name) => words.about(Text::OneUsesQuota, name),
        None => words
            .get(Text::SomeUseQuota)
            .replace("{count}", &quota.count.to_string()),
    };
    let told = told.replace("{size}", &told_file_size(quota.size));
    Question::new(
        words.get(Text::UseQuota),
        told,
        words.get(Text::SendThroughRelay),
    )
    .or(words.get(Text::Cancel))
    .ask_either(window, cx, move |may_use, _, cx| {
        app::apply_later(Action::UseQuota(viewer.clone(), chat.clone(), may_use), cx);
    });
}

pub fn takes_drops(view: Div, state: &State, viewer: &Viewer, words: &Words, cx: &App) -> Div {
    let seen = state.view(viewer);
    let can_attach = seen.is_some_and(|seen| seen.composer.can_attach());
    let chat = state.chat_in(viewer).map(|chat| chat.key.clone());
    let Some(chat) = chat.filter(|_| can_attach) else {
        return view;
    };
    let accent = theme::color(Token::AccentText, cx);
    let place = v_flex()
        .absolute()
        .top(habits(cx).title_bar_height)
        .left_0()
        .right_0()
        .bottom_0()
        .p(layout::DROP_INSET)
        .invisible()
        .group_drag_over::<ExternalPaths>(DROP, Styled::visible)
        .child(
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(layout::WIDE_GAP)
                .rounded(habits(cx).card_radius)
                .border_2()
                .border_dashed()
                .border_color(accent)
                .bg(cx.theme().background.opacity(0.9))
                .child(Icon::new(MoreIcons::Paperclip).large().text_color(accent))
                .child(heading(words.get(Text::DropToAttach), layout::TITLE_TEXT))
                .child(note(words.get(Text::DropLimits), cx)),
        );
    view.group(DROP)
        .on_drop(move |dropped: &ExternalPaths, _, cx| {
            let files = ToAttach::Files(dropped.paths().to_vec());
            app::apply_later(Action::Attach(chat.clone(), files), cx);
        })
        .child(place)
}
