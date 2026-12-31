use std::path::PathBuf;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    Anchor, AnyElement, App, ClipboardItem, Div, FontWeight, Role, SharedString, Window, div,
    relative,
};
use purrdr_desktop_core::{
    Action, FileAct, FileKind, FileStage, FileTrouble, HostFile, HostPath, HostPicture,
    LARGEST_FILE, PictureSource, Text, Token, safe_name, told_file_size,
};

use crate::controls::ButtonLook as _;
use crate::conversation_view::failure;
use crate::files_parts::on_this_system;
use crate::keys::QuickLookFile;
use crate::menu::{Choice, Menu, has_context_menu, opens_menu};
use crate::parts::Words;
use crate::picture_card::came_from;
use crate::system::{System, habits, running};
use crate::system_panels::Question;
use crate::{app, layout, theme};

pub const CONTEXT: &str = "FileCard";
pub const BUTTONS: &str = "FileCardButtons";

#[derive(Clone, Copy, Default)]
pub struct Undrawable<'a> {
    pub told: &'a str,
    pub source: Option<PictureSource>,
}

impl<'a> From<&'a HostPicture> for Undrawable<'a> {
    fn from(picture: &'a HostPicture) -> Self {
        Self {
            told: &picture.told,
            source: picture.source,
        }
    }
}

pub fn file_card(
    id: &SharedString,
    file: &HostPath,
    undrawable: Option<Undrawable<'_>>,
    known: Option<&HostFile>,
    words: &Words,
    cx: &mut App,
) -> AnyElement {
    if known.is_none() {
        act(file, FileAct::Look, cx);
    }
    let kind = kind_of(file, known);
    let is_undrawable = undrawable.is_some() || file.is_undrawable_picture();
    let name = SharedString::from(file.name().to_owned());
    let source = undrawable.and_then(|picture| picture.source);
    let source = source.map(came_from);
    let about = about(kind, source, is_undrawable, known, words, cx);
    let progress = known.and_then(|known| progress(known, words));
    let trouble = known.and_then(|known| trouble(known, words, cx));
    let told = match (&progress, &trouble) {
        (Some((_, told)), _) | (_, Some(told)) => match source {
            Some(source) => format!("{} · {told}", words.get(source)),
            None => told.clone(),
        },
        _ => about,
    };
    let is_refused = matches!(
        known.map(|known| &known.stage),
        Some(FileStage::Failed(FileTrouble::HostTooOld))
    );
    let color = if trouble.is_some() && !is_refused {
        cx.theme().danger
    } else {
        cx.theme().muted_foreground
    };
    let was_not_copied = known
        .is_some_and(|known| known.is_for_copying && matches!(known.stage, FileStage::Failed(_)));
    let title = match was_not_copied {
        true => format!("{name}: {}", words.copying(Text::NothingCopied, cx)),
        false => name.to_string(),
    };
    let described = undrawable.map(|picture| picture.told);
    let told = match described.filter(|described| !described.is_empty()) {
        Some(described) => format!("{described} · {told}"),
        None => told,
    };
    let label = SharedString::from(format!("{title}, {told}"));
    let buttons = buttons(id, file, known, words, cx);
    let (menu_file, menu_words) = (file.clone(), *words);
    let looked_at = file.clone();
    let shown = div()
        .id(id.clone())
        .role(Role::Group)
        .aria_label(label)
        .test_support()
        .key_context(CONTEXT)
        .focusable()
        .tab_stop(true)
        .on_action(move |_: &QuickLookFile, window, cx| {
            let act = match habits(cx).uses_system_panels {
                true => FileAct::QuickLook,
                false => FileAct::Open,
            };
            ask_then(&looked_at, act, window, cx);
        })
        .flex()
        .items_center()
        .gap(layout::WIDE_GAP)
        .w_full()
        .px(layout::WIDE_GAP)
        .py(layout::GAP)
        .rounded(habits(cx).card_radius)
        .bg(theme::color(Token::SurfaceRaised, cx))
        .focus_visible(|shown| {
            shown
                .border_2()
                .border_color(theme::color(Token::AccentText, cx))
        })
        .child(
            icon(kind)
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TIGHT_GAP)
                .child(
                    h_flex()
                        .gap(layout::TAG_GAP)
                        .when(was_not_copied, |line| line.child(failure(cx)))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        ),
                )
                .child(
                    h_flex()
                        .gap(layout::GAP)
                        .text_size(layout::SMALL_TEXT)
                        .text_color(color)
                        .children(progress.map(|(share, _)| bar(share, cx)))
                        .child(div().min_w_0().child(SharedString::from(told))),
                ),
        )
        .child(
            h_flex()
                .flex_none()
                .gap(layout::WIDE_GAP)
                .key_context(BUTTONS)
                .children(buttons),
        );
    has_context_menu(shown, move |_, cx| menu(&menu_file, &menu_words, cx), cx)
}

fn kind_of(file: &HostPath, known: Option<&HostFile>) -> FileKind {
    known.map_or(file.kind(), |known| known.kind(file))
}

pub fn icon(kind: FileKind) -> Icon {
    match kind {
        FileKind::Picture | FileKind::UndrawablePicture => Icon::new(MoreIcons::Image),
        FileKind::Video => Icon::new(MoreIcons::SquarePlay),
        FileKind::Audio => Icon::new(MoreIcons::Music),
        FileKind::WebPage => Icon::new(IconName::Globe),
        FileKind::Program => Icon::new(MoreIcons::SquareTerminal),
        FileKind::Pdf
        | FileKind::Text
        | FileKind::Table
        | FileKind::Document
        | FileKind::Archive
        | FileKind::Other => Icon::new(IconName::File),
    }
}

fn kind_told(kind: FileKind) -> Text {
    match kind {
        FileKind::Picture | FileKind::UndrawablePicture => Text::KindPicture,
        FileKind::Video => Text::KindVideo,
        FileKind::Audio => Text::KindAudio,
        FileKind::Pdf => Text::KindPdf,
        FileKind::WebPage => Text::KindWebPage,
        FileKind::Text => Text::KindText,
        FileKind::Table => Text::KindTable,
        FileKind::Document => Text::KindDocument,
        FileKind::Archive => Text::KindArchive,
        FileKind::Program => Text::KindProgram,
        FileKind::Other => Text::KindFile,
    }
}

fn about(
    kind: FileKind,
    source: Option<Text>,
    is_undrawable: bool,
    known: Option<&HostFile>,
    words: &Words,
    cx: &App,
) -> String {
    let size = known.and_then(|known| known.size).map(told_file_size);
    let done = known.and_then(|known| match known.stage {
        FileStage::Saved => Some(Text::FileSaved),
        FileStage::Copied => Some(Text::FileCopied),
        _ if known.asks_before_reading() => Some(Text::UsesQuota),
        _ => None,
    });
    let limit = match kind {
        kind if kind.is_only_saved() => {
            Some(on_this_system(Text::OnlySaved, Text::OnlySavedOffMac, cx))
        }
        _ if is_undrawable => Some(Text::NoPreviewHere),
        _ => None,
    };
    let parts = [
        Some(words.get(source.unwrap_or(kind_told(kind))).to_owned()),
        size,
        limit.map(|limit| words.get(limit).to_owned()),
        done.map(|done| words.copying(done, cx)),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

pub fn progress(known: &HostFile, words: &Words) -> Option<(f32, String)> {
    let percent = known.percent()?;
    let told = words
        .get(Text::FileProgress)
        .replace("{percent}", &percent.to_string())
        .replace("{size}", &told_file_size(known.size?));
    let whole = u16::try_from(percent).ok()?;
    Some((f32::from(whole) / 100., told))
}

pub fn trouble(known: &HostFile, words: &Words, cx: &App) -> Option<String> {
    let FileStage::Failed(trouble) = &known.stage else {
        return None;
    };
    if let FileTrouble::TooLarge { size: Some(size) } = trouble {
        if known.saves_too_large() {
            let told = words.get(Text::TooLargeToPreviewAt);
            return Some(told.replace("{size}", &told_file_size(*size)));
        }
        if known.cannot_tell_if_saved() {
            let told = words.get(Text::TooLargeToPreviewAt);
            let told = told.replace("{size}", &told_file_size(*size));
            return Some(format!("{told} {}", words.get(Text::CannotTellIfSaved)));
        }
        let can_save = known.too_large.and_then(|too_large| too_large.can_save);
        if let Some(limit) = known.over_the_limit().filter(|_| can_save == Some(true)) {
            return Some(over_the_limit(known, limit, words));
        }
        let told = words.get(Text::TooLargeToDownloadAt);
        let told = told.replace("{size}", &told_file_size(*size));
        return Some(told.replace("{limit}", &told_file_size(LARGEST_FILE)));
    }
    if let FileTrouble::TooLargeToSend { limit } = trouble {
        return Some(over_the_limit(known, *limit, words));
    }
    let text = match trouble {
        FileTrouble::Missing => Text::FileIsGone,
        FileTrouble::NotAFile => Text::NotAFile,
        FileTrouble::NotAllowed => Text::FileNotAllowed,
        FileTrouble::TooLarge { .. } => Text::TooLargeToDownload,
        FileTrouble::Changed => Text::FileJustChanged,
        FileTrouble::HostTooOld => {
            on_this_system(Text::UpdateToOpenFiles, Text::UpdateToOpenFilesOffMac, cx)
        }
        FileTrouble::LostConnection => Text::DownloadCutOff,
        FileTrouble::Unreadable => Text::DownloadFailed,
        FileTrouble::IsProgram => on_this_system(Text::IsAProgram, Text::IsAProgramOffMac, cx),
        FileTrouble::NotRecognized => Text::IsNotRecognized,
        FileTrouble::NotText => Text::NotATextFile,
        FileTrouble::TooLargeToCopy => Text::TooLargeToCopy,
        FileTrouble::UsesQuota => Text::AskAboutQuotaAgain,
        FileTrouble::UnusableName => Text::UnusableNameHere,
        FileTrouble::NotSaved | FileTrouble::TooLargeToSend { .. } => Text::NotSavedHere,
    };
    let size = match trouble {
        FileTrouble::TooLarge { .. } => LARGEST_FILE,
        _ => known.size.unwrap_or_default(),
    };
    Some(words.get(text).replace("{size}", &told_file_size(size)))
}

pub fn over_the_limit(known: &HostFile, limit: u64, words: &Words) -> String {
    let text = match known.over_relay {
        true => Text::TooLargeForRelayTold,
        false => Text::TooLargeToTransferTold,
    };
    let size = told_file_size(known.size.unwrap_or_default());
    let told = words.get(text).replace("{size}", &size);
    told.replace("{limit}", &told_file_size(limit))
}

pub fn bar(share: f32, cx: &App) -> Div {
    div()
        .flex_none()
        .w(layout::PROGRESS_WIDTH)
        .h(layout::PROGRESS_HEIGHT)
        .rounded_full()
        .bg(cx.theme().border)
        .child(
            div()
                .h_full()
                .w(relative(share))
                .rounded_full()
                .bg(theme::color(Token::AccentText, cx)),
        )
}

fn buttons(
    id: &SharedString,
    file: &HostPath,
    known: Option<&HostFile>,
    words: &Words,
    cx: &App,
) -> Vec<AnyElement> {
    let button = |name: &str, label: Text, told: String| {
        Button::new(SharedString::from(format!("{id}-{name}")))
            .plain(cx)
            .small()
            .flex_none()
            .label(words.asking(label, cx))
            .accessibility_label(told)
    };
    let does = |button: Button, act: FileAct| {
        let file = file.clone();
        button
            .on_click(move |_, window, cx| ask_then(&file, act.clone(), window, cx))
            .into_any_element()
    };
    let label = |text: Text| words.get(text).to_owned();
    let is_too_large = known.is_some_and(|known| known.too_large.is_some());
    let stage = known.map(|known| &known.stage);
    match stage {
        Some(FileStage::Reading(_)) => {
            return vec![does(
                button("cancel", Text::Cancel, label(Text::Cancel)),
                FileAct::Cancel,
            )];
        }
        _ if is_too_large => {
            let save = known.filter(|known| known.saves_too_large());
            let save = save.map(|_| save_button(id, file, words, cx).into_any_element());
            let unknown = known.filter(|known| known.cannot_tell_if_saved());
            let again = unknown.map(|_| {
                let asked = file.clone();
                button("again", Text::TryAgain, label(Text::TryAgain))
                    .on_click(move |_, _, cx| act(&asked, FileAct::TryAgain, cx))
                    .into_any_element()
            });
            return save
                .into_iter()
                .chain(again)
                .chain([more(id, file, words, cx)])
                .collect();
        }
        Some(FileStage::Failed(trouble)) if trouble.stays() => {
            return vec![more(id, file, words, cx)];
        }
        Some(FileStage::Failed(FileTrouble::Changed)) => {
            let again = button("again", Text::DownloadAgain, label(Text::DownloadAgain));
            return vec![does(again, FileAct::TryAgain), more(id, file, words, cx)];
        }
        Some(FileStage::Failed(
            FileTrouble::LostConnection | FileTrouble::Unreadable | FileTrouble::NotSaved,
        )) => {
            let again = button("again", Text::TryAgain, label(Text::TryAgain));
            return vec![does(again, FileAct::TryAgain), more(id, file, words, cx)];
        }
        _ => {}
    }
    let kind = kind_of(file, known);
    let waits = known.is_none_or(HostFile::is_being_looked_up);
    let open = can_be_opened(file, known).then(|| {
        let asks = known.is_some_and(HostFile::asks_before_reading);
        let name = match (kind, asks) {
            (FileKind::WebPage, _) => open_in_browser(cx),
            (_, true) => on_this_system(Text::OpenEllipsis, Text::OpenEllipsisOffMac, cx),
            _ => on_this_system(Text::Open, Text::OpenFileOffMac, cx),
        };
        let told = on_this_system(Text::OpenFileNamed, Text::OpenFileNamedOffMac, cx);
        let open = button("open", name, words.about(told, file.name())).disabled(waits);
        does(open, FileAct::Open)
    });
    let save = save_button(id, file, words, cx).disabled(waits);
    let save = save.into_any_element();
    let shown = open.into_iter().chain([save, more(id, file, words, cx)]);
    shown.collect()
}

pub fn save_button(id: &SharedString, file: &HostPath, words: &Words, cx: &App) -> Button {
    let label = on_this_system(Text::SaveEllipsis, Text::SaveAsEllipsis, cx);
    let told = on_this_system(Text::SaveNamed, Text::SaveNamedOffMac, cx);
    let to_save = file.clone();
    Button::new(SharedString::from(format!("{id}-save")))
        .plain(cx)
        .small()
        .flex_none()
        .label(words.asking(label, cx))
        .accessibility_label(words.about(told, file.name()))
        .on_click(move |_, window, cx| save_as(&to_save, window, cx))
}

fn can_be_opened(file: &HostPath, known: Option<&HostFile>) -> bool {
    let is_refused = matches!(
        known.map(|known| &known.stage),
        Some(FileStage::Failed(
            FileTrouble::IsProgram | FileTrouble::NotRecognized
        ))
    );
    !is_refused && !kind_of(file, known).is_only_saved()
}

fn open_in_browser(cx: &App) -> Text {
    on_this_system(
        Text::OpenInBrowserEllipsis,
        Text::OpenInBrowserEllipsisOffMac,
        cx,
    )
}

fn more(id: &SharedString, file: &HostPath, words: &Words, cx: &App) -> AnyElement {
    let button = Button::new(SharedString::from(format!("{id}-more")))
        .ghost()
        .small()
        .flex_none()
        .icon(IconName::Ellipsis)
        .accessibility_label(words.about(Text::MoreForFile, file.name()));
    let (file, words) = (file.clone(), *words);
    opens_menu(
        button,
        Anchor::TopRight,
        move |_, cx| menu(&file, &words, cx),
        cx,
    )
}

fn menu(file: &HostPath, words: &Words, cx: &App) -> Menu {
    let known = app::desktop(cx).read(cx).state().file(file).cloned();
    let known = known.as_ref();
    let is_refused = known.is_none_or(|known| match known.stage {
        _ if known.too_large.is_some() => true,
        FileStage::Failed(trouble) => trouble.stays(),
        _ => known.is_being_looked_up(),
    });
    let cannot_save = is_refused && !known.is_some_and(HostFile::saves_too_large);
    let does = |name: Text, act: FileAct| {
        let file = file.clone();
        Choice::new(words.asking(name, cx))
            .on_choose(move |window, cx| ask_then(&file, act.clone(), window, cx))
    };
    let can_be_opened = can_be_opened(file, known);
    let open = match kind_of(file, known) {
        FileKind::WebPage => open_in_browser(cx),
        _ => on_this_system(Text::Open, Text::OpenFileOffMac, cx),
    };
    let mut menu = Menu::new();
    if can_be_opened {
        menu = menu.choice(does(open, FileAct::Open).disabled(is_refused));
    }
    if can_be_opened && running(cx) == System::Mac {
        menu = menu.choice(does(Text::QuickLook, FileAct::QuickLook).disabled(is_refused));
    }
    let to_save = file.clone();
    let save = on_this_system(Text::SaveFileAsEllipsis, Text::SaveAsEllipsis, cx);
    let save = Choice::new(words.asking(save, cx))
        .disabled(cannot_save)
        .on_choose(move |window, cx| save_as(&to_save, window, cx));
    let path = file.path().to_owned();
    let copy_path = Choice::new(words.copying(Text::CopyPath, cx))
        .on_choose(move |_, cx| cx.write_to_clipboard(ClipboardItem::new_string(path.clone())));
    let why_not = match known {
        Some(known) if matches!(known.stage, FileStage::Failed(FileTrouble::NotText)) => {
            Some(words.get(Text::NotATextFile).to_owned())
        }
        Some(known) if known.is_too_large_to_copy() => {
            let size = told_file_size(known.size.unwrap_or_default());
            Some(words.get(Text::TooLargeToCopy).replace("{size}", &size))
        }
        _ if !may_be_text(kind_of(file, known)) => Some(words.get(Text::NotATextFile).to_owned()),
        _ => None,
    };
    let copy = does(Text::CopyContent, FileAct::CopyText);
    let copy = match why_not {
        Some(why) => copy.disabled(true).detail(why),
        None => copy.disabled(is_refused),
    };
    let (host, shown) = (file.host().clone(), file.path().to_owned());
    let show = Choice::new(words.get(Text::ShowInFilesWindow)).on_choose(move |_, cx| {
        app::apply_later(Action::ShowInFiles(host.clone(), shown.clone()), cx)
    });
    menu.choice(save)
        .choice(show)
        .separator()
        .choice(copy_path)
        .choice(copy)
}

fn may_be_text(kind: FileKind) -> bool {
    match kind {
        FileKind::WebPage
        | FileKind::Text
        | FileKind::Table
        | FileKind::Program
        | FileKind::Other => true,
        FileKind::Picture
        | FileKind::UndrawablePicture
        | FileKind::Video
        | FileKind::Audio
        | FileKind::Pdf
        | FileKind::Document
        | FileKind::Archive => false,
    }
}

fn act(file: &HostPath, act: FileAct, cx: &mut App) {
    app::apply_later(Action::OnFile(file.clone(), act), cx);
}

pub fn ask_then(file: &HostPath, wanted: FileAct, window: &mut Window, cx: &mut App) {
    let state = app::desktop(cx).read(cx).state();
    let words = Words(state.language);
    let known = state.file(file);
    if known.is_none_or(HostFile::is_being_looked_up) {
        return;
    }
    let size = known.and_then(|known| known.size).map(told_file_size);
    let uses_quota = known.is_some_and(HostFile::asks_before_reading)
        && !matches!(wanted, FileAct::Cancel | FileAct::CopyText);
    let quota = words.get(Text::UsesQuotaOverRelay);
    let name = file.name();
    let question = match (kind_of(file, known), &wanted) {
        (FileKind::WebPage, FileAct::Open) => {
            let told = words.get(on_this_system(
                Text::WhatWebPagesDo,
                Text::WhatWebPagesDoOffMac,
                cx,
            ));
            let told = match uses_quota {
                true => format!("{told}\n\n{quota}"),
                false => told.to_owned(),
            };
            Question::new(
                words.about(
                    on_this_system(Text::AskToOpenWebPage, Text::OpenPageInBrowserOffMac, cx),
                    name,
                ),
                told,
                words.get(on_this_system(
                    Text::OpenInBrowser,
                    Text::OpenInBrowserOffMac,
                    cx,
                )),
            )
        }
        (FileKind::WebPage, FileAct::QuickLook) => {
            let told = words.get(Text::WhatWebPagesShow);
            let told = match uses_quota {
                true => format!("{told}\n\n{quota}"),
                false => told.to_owned(),
            };
            Question::new(
                words.about(Text::AskToLookAtWebPage, name),
                told,
                words.get(Text::QuickLook),
            )
        }
        _ if uses_quota => {
            let title = words.about(Text::AskToDownload, name);
            let title = title.replace("{size}", &size.unwrap_or_default());
            Question::new(title, quota, words.get(Text::Download))
        }
        _ => return act(file, wanted, cx),
    };
    let file = file.clone();
    question
        .or(words.get(Text::Cancel))
        .ask(window, cx, move |_, cx| act(&file, wanted.clone(), cx));
}

pub fn save_as(file: &HostPath, window: &mut Window, cx: &mut App) {
    let folder = dirs::download_dir().or_else(dirs::home_dir);
    let folder = folder.unwrap_or_else(|| PathBuf::from("/"));
    let picked = cx.prompt_for_new_path(&folder, Some(&safe_name(file.name())));
    let file = file.clone();
    window
        .spawn(cx, async move |cx| {
            if let Ok(Ok(Some(place))) = picked.await {
                cx.update(|window, cx| ask_then(&file, FileAct::Save(place), window, cx))
                    .ok();
            }
        })
        .detach();
}
