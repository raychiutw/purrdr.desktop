use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, Role, div};
use purrdr_desktop_core::{
    FilesAct, FilesTrouble, FilesWindow, HostId, Text, Token, Transfer, TransferStatus,
    told_file_size,
};

use crate::controls::ButtonLook as _;
use crate::files_parts::{act, said, show_in_folder, why};
use crate::parts::{Words, labelled};
use crate::{layout, theme};

pub fn share_done(transfers: &[Transfer]) -> Option<f32> {
    let active = transfers.iter().filter(|kept| kept.is_active());
    let (done, total) = active.fold((0, 0), |(done, total), kept| {
        (done + kept.done, total + kept.total)
    });
    (total > 0).then(|| share(done, total))
}

fn share(done: u64, total: u64) -> f32 {
    (done as f64 / total.max(1) as f64 * 100.).min(100.) as f32
}

pub fn list(shown: &FilesWindow, words: &Words, cx: &App) -> Div {
    let is = |wanted: fn(&Transfer) -> bool| {
        let transfers = shown.transfers.iter().filter(move |kept| wanted(kept));
        transfers.collect::<Vec<_>>()
    };
    let active = is(Transfer::is_active);
    let failed = is(Transfer::has_failed);
    let done = is(|kept| matches!(kept.status, TransferStatus::Done { .. }));
    let host = &shown.host;
    let sections = [
        (!active.is_empty()).then(|| under_way(host, &active, words, cx)),
        (!failed.is_empty()).then(|| not_finished(host, &failed, words, cx)),
        (!done.is_empty()).then(|| finished(host, &done, words, cx)),
    ];
    v_flex()
        .w(layout::TRANSFERS_WIDTH)
        .gap(layout::CARD_INSET)
        .text_size(layout::BODY_TEXT)
        .children(sections.into_iter().flatten())
}

fn head(title: String, buttons: Vec<Button>) -> Div {
    h_flex()
        .w_full()
        .gap(layout::GAP)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(said(title, Role::Heading)),
        )
        .children(buttons)
}

fn shown_name(kept: &Transfer, words: &Words) -> String {
    if kept.is_folder {
        words.about(Text::NamedFolder, &kept.name)
    } else {
        kept.name.clone()
    }
}

fn way(kept: &Transfer, cx: &App) -> Icon {
    let icon = if kept.is_upload {
        MoreIcons::Upload
    } else {
        MoreIcons::Download
    };
    Icon::new(icon)
        .small()
        .flex_none()
        .text_color(theme::color(Token::AccentText, cx))
}

fn time_left(left: Duration, words: &Words) -> String {
    match left.as_secs() {
        seconds @ 0..60 => words.counted(Text::AboutSecondsLeft, seconds.max(1)),
        seconds => words.counted(Text::AboutMinutesLeft, seconds.div_ceil(60)),
    }
}

fn progress(kept: &Transfer, words: &Words) -> String {
    if kept.status != TransferStatus::UnderWay {
        return words.get(Text::TransferWaiting).to_owned();
    }
    let (done, total) = (told_file_size(kept.done), told_file_size(kept.total));
    let unit = total.rsplit(' ').next().unwrap_or_default();
    let done = done.strip_suffix(unit).map_or(done.as_str(), str::trim_end);
    let shown = words.get(Text::TransferProgress);
    let shown = shown.replace("{done}", done).replace("{total}", &total);
    let left = kept.time_left.map(|left| time_left(left, words));
    [Some(shown), left]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn under_way(host: &HostId, active: &[&Transfer], words: &Words, cx: &App) -> Div {
    let title = match active.len() {
        1 => words.get(Text::OneTransferUnderWay).to_owned(),
        count => words.counted(Text::TransfersUnderWay, count),
    };
    let of_host = host.clone();
    let cancel_all = Button::new("cancel-all-transfers")
        .plain(cx)
        .small()
        .label(words.get(Text::CancelAll))
        .on_click(move |_, _, cx| act(&of_host, FilesAct::CancelAllTransfers, cx));
    let rows = active.iter().enumerate().map(|(place, kept)| {
        let (name, told) = (shown_name(kept, words), progress(kept, words));
        let id = kept.id;
        let host = host.clone();
        labelled(
            ("transfer", place),
            Role::ListItem,
            format!("{name}, {told}").into(),
        )
        .flex()
        .items_center()
        .gap(layout::GAP)
        .child(way(kept, cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(layout::TAG_GAP)
                .child(
                    h_flex()
                        .w_full()
                        .gap(layout::GAP)
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                        .child(
                            div()
                                .flex_none()
                                .text_color(cx.theme().muted_foreground)
                                .child(told),
                        ),
                )
                .child(
                    Progress::new(("transfer-bar", place))
                        .value(share(kept.done, kept.total))
                        .accessibility_label(name.clone())
                        .h(layout::TRANSFER_BAR),
                ),
        )
        .child(
            Button::new(("cancel-transfer", place))
                .plain(cx)
                .small()
                .rounded_full()
                .icon(IconName::Close)
                .accessibility_label(words.about(Text::CancelTransferOf, &name))
                .on_click(move |_, _, cx| act(&host, FilesAct::CancelTransfer(id), cx)),
        )
    });
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(head(title, vec![cancel_all]))
        .children(rows)
}

fn not_finished(host: &HostId, failed: &[&Transfer], words: &Words, cx: &App) -> Div {
    let title = words.counted(Text::TransfersNotFinished, failed.len());
    let ids: Vec<_> = failed.iter().map(|kept| kept.id).collect();
    let again = failed.iter().filter(|kept| kept.can_try_again());
    let again: Vec<_> = again.map(|kept| kept.id).collect();
    let (of_host, to_try) = (host.clone(), host.clone());
    let clear = Button::new("clear-failed-transfers")
        .plain(cx)
        .small()
        .label(words.get(Text::ClearTransfers))
        .on_click(move |_, _, cx| {
            for id in &ids {
                act(&of_host, FilesAct::DismissTransfer(*id), cx);
            }
        });
    let again = (!again.is_empty()).then(|| {
        Button::new("try-transfers-again")
            .plain(cx)
            .small()
            .label(words.counted(Text::TryTheseAgain, again.len()))
            .on_click(move |_, _, cx| {
                for id in &again {
                    act(&to_try, FilesAct::TryTransferAgain(*id), cx);
                }
            })
    });
    let mark = || {
        Icon::new(IconName::TriangleAlert)
            .small()
            .flex_none()
            .text_color(cx.theme().danger)
    };
    let rows = failed.iter().enumerate().map(|(place, kept)| {
        let trouble = match kept.status {
            TransferStatus::Failed(trouble) => trouble,
            _ => FilesTrouble::Failed,
        };
        let (name, why) = (shown_name(kept, words), why(trouble, words));
        labelled(
            ("failed-transfer", place),
            Role::ListItem,
            format!("{name}, {why}").into(),
        )
        .flex()
        .items_center()
        .gap(layout::GAP)
        .child(mark())
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(
            div()
                .flex_none()
                .max_w_1_2()
                .text_color(cx.theme().danger)
                .child(why),
        )
    });
    let was_cut_off = failed.iter().any(|kept| {
        let stopped = [FilesTrouble::Offline, FilesTrouble::Interrupted];
        kept.is_upload
            && (!kept.is_folder || kept.arrives_whole)
            && matches!(kept.status, TransferStatus::Failed(why) if stopped.contains(&why))
    });
    let left = if failed.iter().any(|kept| kept.may_leave_a_part()) {
        Some(Text::UploadMayLeaveAPart)
    } else {
        was_cut_off.then_some(Text::UploadLeftNothing)
    };
    let is_unsure = failed.iter().any(|kept| kept.is_unsure());
    let notes = [left, is_unsure.then_some(Text::NotSentTwice)];
    let notes = notes.into_iter().flatten().map(|told| {
        div()
            .text_color(cx.theme().muted_foreground)
            .child(said(words.get(told), Role::Label))
    });
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(head(
            title,
            [Some(clear), again].into_iter().flatten().collect(),
        ))
        .children(rows)
        .children(notes)
}

fn last_place(done: &[&Transfer]) -> Option<PathBuf> {
    done.iter().rev().find_map(|kept| match &kept.status {
        TransferStatus::Done { place, .. } => place.clone(),
        _ => None,
    })
}

fn finished(host: &HostId, done: &[&Transfer], words: &Words, cx: &App) -> Div {
    let of_host = host.clone();
    let ids: Vec<_> = done.iter().map(|kept| kept.id).collect();
    let clear = Button::new("clear-transfers")
        .plain(cx)
        .small()
        .label(words.get(Text::ClearTransfers))
        .on_click(move |_, _, cx| {
            for id in &ids {
                act(&of_host, FilesAct::DismissTransfer(*id), cx);
            }
        });
    let reveal = last_place(done).map(|place| {
        Button::new("reveal-download")
            .plain(cx)
            .small()
            .label(words.get(show_in_folder(cx)))
            .on_click(move |_, _, cx| cx.reveal_path(&place))
    });
    let rows = done.iter().enumerate().map(|(place, kept)| {
        let kept_as = match &kept.status {
            TransferStatus::Done { kept_as, .. } => kept_as.as_deref(),
            _ => None,
        };
        let is_renamed = kept_as.is_some();
        let name = match kept_as {
            Some(name) if kept.is_folder => words.about(Text::FolderSavedAs, name),
            Some(name) => words.about(Text::FileSavedAs, name),
            None => shown_name(kept, words),
        };
        let how = words.get(if kept.is_upload {
            Text::WasUploaded
        } else {
            Text::WasDownloaded
        });
        let left_out = match &kept.status {
            TransferStatus::Done { left_out, .. } if !left_out.is_empty() => {
                Some(words.counted(Text::LeftOutItems, left_out.len()))
            }
            _ => None,
        };
        let missing = match &kept.status {
            TransferStatus::Done { left_out, .. } => left_out.as_slice(),
            _ => &[],
        };
        let missing = missing.iter();
        let missing = missing.map(|item| format!("{} · {}", item.name, why(item.trouble, words)));
        let left_out: Vec<_> = left_out.into_iter().chain(missing).collect();
        let told = told_file_size(kept.total);
        let label: Vec<_> = [name.clone(), how.to_owned()]
            .into_iter()
            .chain(left_out.clone())
            .collect();
        labelled(
            ("done-transfer", place),
            Role::ListItem,
            label.join(", ").into(),
        )
        .flex()
        .items_center()
        .gap(layout::GAP)
        .child(
            Icon::new(IconName::Check)
                .small()
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().when(!is_renamed, |line| line.truncate()).child(name))
                .children(left_out.into_iter().map(|told| {
                    div()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(told)
                })),
        )
        .child(
            div()
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{how} · {told}")),
        )
    });
    v_flex()
        .w_full()
        .gap(layout::WIDE_GAP)
        .child(head(
            words.get(Text::TransfersFinished).to_owned(),
            [Some(clear), reveal].into_iter().flatten().collect(),
        ))
        .children(rows)
}
