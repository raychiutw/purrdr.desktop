use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Role, ScrollHandle, SharedString,
    Subscription, Window, div,
};
use jiff::ZonedDateTime;
use purrdr_desktop_core::{
    Counted, Deleting, Desktop, DestinationFolder, DestinationPicker, FileChange, FileFacts,
    FilesAct, FilesOutcome, FilesQuestion, FilesTrouble, FilesWindow, HostId, NotDone, Placement,
    SameName, SameNameQuestion, Text, Token, TooLarge, Transfer, Typed, listed_in_a_sentence,
    told_file_size, told_file_time,
};

use crate::controls::{ButtonLook as _, CheckBox, outlined};
use crate::dialogs::OpensDialogs as _;
use crate::files_parts::{act, done, icon, items, on_this_system, said, why};
use crate::files_window::choose_where_to_save;
use crate::folder_view::{self, CONTEXT as FOLDERS};
use crate::keys::{EnterFolder, FolderDown, FolderUp, LeaveFolder};
use crate::parts::{Words, heading, labelled, note, paragraph, small_note, warning};
use crate::system::habits;
use crate::system_panels::Question;
use crate::{layout, theme};

pub struct FilesQuestions {
    desktop: Entity<Desktop>,
    host: HostId,
    asked: Option<FilesQuestion>,
    told: Option<FilesOutcome>,
    form: Option<(Form, DialogId)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    SameName,
    Destination,
    Outcome,
}

impl FilesQuestions {
    pub fn new(
        desktop: Entity<Desktop>,
        host: HostId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        cx.defer_in(window, Self::changed);
        Self {
            desktop,
            host,
            asked: None,
            told: None,
            form: None,
        }
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(shown) = state.files_window(&self.host).cloned() else {
            return;
        };
        let question = shown.question.clone();
        let question = question.filter(
            |question| !matches!(question, FilesQuestion::Delete(deleting) if deleting.is_counting),
        );
        let has_choices = matches!(
            &question,
            Some(FilesQuestion::SameName(asked)) if !asked.needs_update
        );
        let outcome = shown.outcome.as_ref();
        let outcome = outcome.filter(|outcome| !outcome.not_done.is_empty());
        let is_unsure = outcome.is_some_and(FilesOutcome::is_all_unsure);
        let form = if has_choices {
            Some(Form::SameName)
        } else if question.is_some() {
            None
        } else if shown.destination.is_some() {
            Some(Form::Destination)
        } else {
            outcome.filter(|_| !is_unsure).map(|_| Form::Outcome)
        };
        self.show(form, window, cx);
        let asked = question.filter(|_| !has_choices);
        if std::mem::replace(&mut self.asked, asked.clone()) != asked
            && let Some(question) = asked
        {
            ask(question, &shown, &words, window, cx);
        }
        let told = outcome.filter(|_| is_unsure).cloned();
        if std::mem::replace(&mut self.told, told.clone()) != told
            && let Some(told) = told
        {
            tell_unsure(&self.host, told.change, &words, window, cx);
        }
    }

    fn show(&mut self, wanted: Option<Form>, window: &mut Window, cx: &mut Context<Self>) {
        if self.form.map(|(form, _)| form) == wanted {
            return;
        }
        if let Some((_, dialog)) = self.form.take() {
            window.close_dialog_by_id(dialog, cx);
        }
        let Some(form) = wanted else { return };
        let (desktop, host) = (self.desktop.clone(), self.host.clone());
        let dialog = match form {
            Form::SameName => {
                let view = cx.new(|cx| SameNameForm::new(desktop, host.clone(), window, cx));
                let focus = view.read(cx).keep.clone();
                let (answered, ok) = (view.clone(), host.clone());
                let dialog = window.show_dialog(cx, move |dialog, _, _| {
                    let (answered, ok, no) = (answered.clone(), ok.clone(), ok.clone());
                    dialog
                        .w(layout::FILES_DIALOG_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(move |_, _, cx| {
                            let form = answered.read(cx);
                            if form.is_reached(cx) {
                                answer(&ok, SameName::KeepBoth, form.for_the_rest, cx);
                            }
                            false
                        })
                        .on_cancel(move |_, _, cx| {
                            act(&no, FilesAct::CancelPlacing, cx);
                            false
                        })
                        .child(view.clone())
                });
                focus.focus(window, cx);
                dialog
            }
            Form::Destination => {
                let view = cx.new(|cx| DestinationForm::new(desktop, host.clone(), cx));
                let focus = view.read(cx).list.clone();
                let asked = view.clone();
                let dialog = window.show_dialog(cx, move |dialog, _, _| {
                    let (asked, no) = (asked.clone(), host.clone());
                    dialog
                        .w(layout::FILES_DIALOG_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(move |_, _, cx| {
                            asked.update(cx, |form, cx| form.confirm(cx));
                            false
                        })
                        .on_cancel(move |_, _, cx| {
                            act(&no, FilesAct::CancelPlacing, cx);
                            false
                        })
                        .child(view.clone())
                });
                focus.focus(window, cx);
                dialog
            }
            Form::Outcome => {
                let view = cx.new(|cx| {
                    cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
                    OutcomeForm {
                        desktop,
                        host: host.clone(),
                        main: cx.focus_handle(),
                    }
                });
                let focus = view.read(cx).main.clone();
                let dialog = window.show_dialog(cx, move |dialog, _, _| {
                    let (ok, no) = (host.clone(), host.clone());
                    let answered = view.clone();
                    dialog
                        .w(layout::FILES_DIALOG_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(move |_, _, cx| {
                            if let Some(wanted) = answered.read(cx).main_act(cx) {
                                act(&ok, wanted, cx);
                            }
                            false
                        })
                        .on_cancel(move |_, _, cx| {
                            act(&no, FilesAct::DismissOutcome, cx);
                            false
                        })
                        .child(view.clone())
                });
                focus.focus(window, cx);
                dialog
            }
        };
        self.form = Some((form, dialog));
    }
}

fn answer(host: &HostId, choice: SameName, for_the_rest: bool, cx: &mut App) {
    act(
        host,
        FilesAct::AnswerSameName {
            choice,
            for_the_rest,
        },
        cx,
    );
}

fn tell_unsure(
    host: &HostId,
    change: FileChange,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let host = host.clone();
    Question::new(
        words.copying(not_sure(change), cx),
        words.get(Text::NotSureItFinishedTold),
        words.get(Text::ReloadFolder),
    )
    .or(words.get(Text::CloseNotice))
    .ask_either(window, cx, move |reloads, _, cx| {
        act(&host, FilesAct::DismissOutcome, cx);
        if reloads {
            act(&host, FilesAct::Reload, cx);
        }
    });
}

fn ask(
    question: FilesQuestion,
    shown: &FilesWindow,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let host = shown.host.clone();
    let answered = move |agrees: bool, _: &mut Window, cx: &mut App| {
        act(&host, FilesAct::Answer(agrees), cx);
    };
    match question {
        FilesQuestion::OpenPage(name) => {
            let title = on_this_system(Text::OpenPageInBrowser, Text::OpenPageInBrowserOffMac, cx);
            let yes = on_this_system(Text::OpenInBrowser, Text::OpenInBrowserOffMac, cx);
            Question::new(
                words.about(title, &name),
                words.get(on_this_system(
                    Text::OpenPageInBrowserTold,
                    Text::OpenPageInBrowserToldOffMac,
                    cx,
                )),
                words.get(yes),
            )
            .or(words.get(Text::Cancel))
            .ask_either(window, cx, answered);
        }
        FilesQuestion::LookAtPage(name) => {
            Question::new(
                words.about(Text::AskToLookAtWebPage, &name),
                words.get(Text::LookAtPageTold),
                words.get(Text::QuickLook),
            )
            .or(words.get(Text::Cancel))
            .ask_either(window, cx, answered);
        }
        FilesQuestion::CannotOpen {
            path,
            name,
            is_program,
        } => {
            let host = shown.host.clone();
            let told = match is_program {
                true => on_this_system(
                    Text::CannotOpenProgramTold,
                    Text::CannotOpenProgramToldOffMac,
                    cx,
                ),
                false => Text::CannotOpenUnknownTold,
            };
            Question::new(
                words.about(Text::CannotOpenProgram, &name),
                words.get(told),
                words.asking(Text::DownloadEllipsis, cx),
            )
            .or(words.get(Text::Cancel))
            .ask_either(window, cx, move |downloads, _, cx| {
                act(&host, FilesAct::Answer(false), cx);
                if downloads {
                    choose_where_to_save(host.clone(), vec![path.clone()], cx);
                }
            });
        }
        FilesQuestion::UseRelay {
            count,
            name,
            size: bytes,
        } => {
            let title = match count {
                1 => words.about(Text::AskToSendOverRelay, &name),
                count => words.counted(Text::AskToSendManyOverRelay, count),
            };
            let told = match bytes {
                Some(bytes) => {
                    let told = words.get(Text::SendOverRelayTold);
                    told.replace("{size}", &told_file_size(bytes))
                }
                None => words.get(Text::SendUnknownOverRelayTold).to_owned(),
            };
            Question::new(title, told, words.get(Text::SendThroughRelay))
                .or(words.get(Text::Cancel))
                .ask_either(window, cx, answered);
        }
        FilesQuestion::TooLarge(large) => {
            let (title, told) = too_large(&large, words);
            Question::new(title, told, words.get(Text::Ok)).ask_either(window, cx, answered);
        }
        FilesQuestion::Delete(deleting) => ask_to_delete(&deleting, shown, words, window, cx),
        FilesQuestion::LeaveTransfers(count) => {
            let mut transfers = shown.transfers.iter();
            let leaves_a_part = |kept: &Transfer| kept.is_active() && kept.may_leave_a_part();
            let part = transfers.any(leaves_a_part);
            let part = part.then_some(Text::CancellingLeavesAPart);
            let told = [Some(Text::FilesStillTransferringTold), part];
            let told = told.into_iter().flatten();
            Question::new(
                words.counted(Text::FilesStillTransferring, count),
                words.sentences(told.map(|told| words.get(told).to_owned())),
                words.get(Text::ContinueInBackground),
            )
            .or(words.get(Text::CancelTransfers))
            .ask_either(window, cx, answered);
        }
        FilesQuestion::SameName(question) => {
            let host = shown.host.clone();
            Question::new(
                same_name_title(&question, words),
                words.about(Text::OnlyKeepBoth, &question.kept_as),
                words.get(Text::KeepBoth),
            )
            .or(words.get(Text::Cancel))
            .ask_either(window, cx, move |keeps, _, cx| {
                if keeps {
                    answer(&host, SameName::KeepBoth, false, cx);
                } else {
                    act(&host, FilesAct::CancelPlacing, cx);
                }
            });
        }
    }
}

fn too_large(large: &TooLarge, words: &Words) -> (String, String) {
    let told = words.get(if large.is_relayed {
        Text::TooLargeForRelayTold
    } else {
        Text::TooLargeToTransferTold
    });
    let title = match (large.count, large.is_relayed) {
        (1, true) => words.about(Text::TooLargeForRelay, &large.name),
        (1, false) => words.about(Text::TooLargeToTransfer, &large.name),
        (count, _) => words.counted(Text::ManyTooLarge, count),
    };
    let told = told
        .replace("{size}", &told_file_size(large.size))
        .replace("{limit}", &format!("{} MiB", large.limit >> 20));
    let told = match large.count {
        1 => told,
        _ => format!("{}\n{told}", large.name),
    };
    (title, told)
}

const NAMED_AT_ONCE: usize = 3;

fn ask_to_delete(
    deleting: &Deleting,
    shown: &FilesWindow,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let host = shown.host.clone();
    if let Some(trouble) = deleting.trouble {
        let told = why(trouble, words);
        let title = words.about(Text::CannotDelete, &deleting.name);
        Question::new(title, told, words.get(Text::Ok)).ask_either(window, cx, move |_, _, cx| {
            act(&host, FilesAct::Answer(false), cx);
        });
        return;
    }
    let title = match (deleting.items, deleting.is_folder) {
        (1, true) => words.about(Text::AskToDeleteFolder, &deleting.name),
        (1, false) => words.about(Text::AskToDeleteFile, &deleting.name),
        (count, _) if !deleting.has_folder => words.counted(Text::AskToDeleteOnlyFiles, count),
        (count, _) => words.counted(Text::AskToDeleteFiles, count),
    };
    let names_them = !deleting.has_folder && (2..=NAMED_AT_ONCE).contains(&deleting.items);
    let told = match (deleting.items, deleting.folders) {
        (1, 0) if !deleting.is_folder => Text::DeletingFileTold,
        _ if names_them => Text::DeletingNamedTold,
        (_, 0) => Text::DeletingFilesTold,
        _ => Text::DeletingFoldersTold,
    };
    let told = words
        .get(told)
        .replace("{host}", &shown.host_name)
        .replace("{files}", &deleting.files.to_string())
        .replace("{folders}", &deleting.folders.to_string());
    let names = deleting.names.iter();
    let names: Vec<_> = names
        .map(|name| words.about(Text::NamedInQuotes, name))
        .collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let told = told.replace("{names}", &listed_in_a_sentence(&names, words.0));
    Question::new(title, told, words.get(Text::DeleteFiles))
        .or(words.get(Text::Cancel))
        .destructive()
        .ask_either(window, cx, move |deletes, _, cx| {
            act(&host, FilesAct::Answer(deletes), cx);
        });
}

fn same_name_title(question: &SameNameQuestion, words: &Words) -> String {
    let title = if question.is_folder {
        Text::FolderAlreadyIn
    } else {
        Text::AlreadyIn
    };
    let title = words.about(title, &question.name);
    title.replace("{folder}", &question.folder)
}

struct SameNameForm {
    desktop: Entity<Desktop>,
    host: HostId,
    for_the_rest: bool,
    keep: FocusHandle,
    asked: Option<(String, usize, bool)>,
}

impl SameNameForm {
    fn new(
        desktop: Entity<Desktop>,
        host: HostId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&desktop, window, |form, _, window, cx| {
            let asked = form.item(cx);
            if asked.is_some() && form.asked != asked {
                form.asked = asked;
                form.keep.focus(window, cx);
            }
            cx.notify();
        })
        .detach();
        let mut form = Self {
            desktop,
            host,
            for_the_rest: false,
            keep: cx.focus_handle(),
            asked: None,
        };
        form.asked = form.item(cx);
        form
    }

    fn question(&self, cx: &App) -> Option<SameNameQuestion> {
        let shown = self.desktop.read(cx).state().files_window(&self.host)?;
        match &shown.question {
            Some(FilesQuestion::SameName(question)) => Some(question.clone()),
            _ => None,
        }
    }

    fn item(&self, cx: &App) -> Option<(String, usize, bool)> {
        let question = self.question(cx)?;
        Some((question.name, question.others, self.is_reached(cx)))
    }

    fn is_reached(&self, cx: &App) -> bool {
        let shown = self.desktop.read(cx).state().files_window(&self.host);
        shown.is_some_and(|shown| shown.is_reached)
    }
}

fn facts(
    title: Text,
    name: &str,
    is_folder: bool,
    facts: FileFacts,
    words: &Words,
    cx: &App,
) -> impl IntoElement + use<> {
    let now = ZonedDateTime::now();
    let held = facts.size.map(told_file_size);
    let at = facts.modified_at;
    let at = at.map(|at| told_file_time(at, &now, words.0));
    let count = facts
        .items
        .map(|count| items(usize::try_from(count).unwrap_or(usize::MAX), words));
    let told: Vec<_> = [count, held, at].into_iter().flatten().collect();
    let title = words.get(title);
    let label = format!("{title}, {}", told.join(", "));
    let card = labelled(title, Role::Group, label.into())
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(layout::GAP)
        .p(layout::WIDE_GAP)
        .rounded(habits(cx).card_radius)
        .bg(cx.theme().group_box)
        .child(
            icon(name, is_folder)
                .flex_none()
                .text_color(theme::color(Token::AccentText, cx)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(title)
                .children(told.into_iter().map(|told| {
                    div()
                        .text_size(layout::SMALL_TEXT)
                        .text_color(cx.theme().muted_foreground)
                        .child(told)
                })),
        );
    outlined(card, cx)
}

impl Render for SameNameForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(question) = self.question(cx) else {
            return v_flex();
        };
        let told = match (question.is_folder, question.inside, question.placement) {
            (true, Some(count), _) => words.counted(Text::ReplacingFolderTold, count),
            (true, None, _) => words.get(Text::ReplacingFolderUncounted).to_owned(),
            (false, _, Placement::Upload) => words.get(Text::ReplacingUploadTold).to_owned(),
            (false, ..) => words.get(Text::ReplacingTold).to_owned(),
        };
        let told = if question.can_replace {
            told
        } else {
            words.get(Text::FileDifferentKind).to_owned()
        };
        let is_upload = question.placement == Placement::Upload;
        let cards = is_upload.then(|| {
            let (name, is_folder) = (&question.name, question.is_folder);
            h_flex()
                .w_full()
                .items_stretch()
                .gap(layout::GAP)
                .child(facts(
                    Text::OnTheHost,
                    name,
                    is_folder,
                    question.there,
                    &words,
                    cx,
                ))
                .child(facts(
                    Text::ToBeUploaded,
                    name,
                    is_folder,
                    question.coming,
                    &words,
                    cx,
                ))
        });
        let rest = match question.others {
            0 => None,
            1 => Some(words.get(Text::DoTheSameForOne).to_owned()),
            others => Some(words.counted(Text::DoTheSameForRest, others)),
        };
        let view = cx.entity();
        let for_the_rest = self.for_the_rest && rest.is_some();
        let rest = rest.map(|rest| {
            CheckBox::new("for-the-rest", rest, for_the_rest, move |is_on, _, cx| {
                view.update(cx, |form, cx| {
                    form.for_the_rest = is_on;
                    cx.notify();
                });
            })
        });
        let is_offline = !self.is_reached(cx);
        let offline = state.files_window(&self.host).filter(|_| is_offline);
        let offline = offline.map(|shown| {
            let told = words.get(Text::FolderOffline);
            told.replace("{host}", &shown.host_name)
        });
        let answers = |button: Button, choice| {
            let host = self.host.clone();
            let button = button.disabled(is_offline);
            button.on_click(cx.listener(move |form, _, _, cx| {
                answer(&host, choice, for_the_rest, cx);
                form.for_the_rest = false;
            }))
        };
        let replace = question.can_replace.then(|| {
            let button = Button::new("replace-file").label(words.get(Text::Replace));
            let button = if is_offline {
                button.plain(cx)
            } else {
                button.destructive(cx)
            };
            answers(button, SameName::Replace)
        });
        let other = if question.can_skip && !is_offline {
            let button = Button::new("skip-file")
                .plain(cx)
                .label(words.get(Text::Skip));
            answers(button, SameName::Skip)
        } else {
            let host = self.host.clone();
            Button::new("cancel-placing")
                .plain(cx)
                .label(words.get(Text::Cancel))
                .on_click(move |_, _, cx| act(&host, FilesAct::CancelPlacing, cx))
        };
        let keep = Button::new("keep-both")
            .main(cx)
            .track_focus(&self.keep)
            .label(words.get(Text::KeepBoth));
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(
                &same_name_title(&question, &words),
                layout::BODY_TEXT,
            ))
            .child(paragraph(&told))
            .children(cards)
            .child(note(&words.about(Text::KeepsBothAs, &question.kept_as), cx))
            .children(rest)
            .children(offline.map(|told| note(&told, cx)))
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .children(replace)
                    .child(div().flex_1())
                    .child(other)
                    .child(answers(keep, SameName::KeepBoth)),
            )
    }
}

struct Making {
    name: Entity<InputState>,
    _typed: Subscription,
}

struct DestinationForm {
    desktop: Entity<Desktop>,
    host: HostId,
    list: FocusHandle,
    scroll: ScrollHandle,
    making: Option<Making>,
    chosen: Option<String>,
}

impl DestinationForm {
    fn new(desktop: Entity<Desktop>, host: HostId, cx: &mut Context<Self>) -> Self {
        cx.observe(&desktop, |form, _, cx| {
            let chosen = form.picker(cx).map(|picker| picker.chosen);
            if form.chosen != chosen {
                form.chosen = chosen;
                form.making = None;
                let shown = form.picker(cx);
                let place = shown.and_then(|picker| {
                    let mut folders = picker.folders.iter();
                    folders.position(|folder| folder.path == picker.chosen)
                });
                if let Some(place) = place {
                    form.scroll.scroll_to_item(place);
                }
            }
            cx.notify();
        })
        .detach();
        let mut form = Self {
            desktop,
            host,
            list: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            making: None,
            chosen: None,
        };
        form.chosen = form.picker(cx).map(|picker| picker.chosen);
        form
    }

    fn picker(&self, cx: &App) -> Option<DestinationPicker> {
        let state = self.desktop.read(cx).state();
        state.files_window(&self.host)?.destination.clone()
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let wanted = match &self.making {
            Some(making) => {
                let name = Typed::new(making.name.read(cx).value().as_str());
                FilesAct::NewFolderIn(name)
            }
            None => FilesAct::Place,
        };
        act(&self.host, wanted, cx);
    }

    fn make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = Words(self.desktop.read(cx).state().language);
        let name =
            cx.new(|cx| InputState::new(window, cx).default_value(words.get(Text::UntitledFolder)));
        name.update(cx, |name, cx| {
            name.select_all(window, cx);
            name.focus(window, cx);
        });
        let typed = cx.subscribe(&name, |form, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                form.confirm(cx);
            }
        });
        self.making = Some(Making {
            name,
            _typed: typed,
        });
        cx.notify();
    }

    fn step(&self, is_down: bool, cx: &mut Context<Self>) {
        let Some(picker) = self.picker(cx) else {
            return;
        };
        let mut folders = picker.folders.iter();
        let place = folders.position(|folder| folder.path == picker.chosen);
        let next = match place {
            None => 0,
            Some(place) if is_down => place + 1,
            Some(place) => place.saturating_sub(1),
        };
        if let Some(folder) = picker.folders.get(next) {
            act(&self.host, FilesAct::PlaceIn(folder.path.clone()), cx);
        }
    }

    fn unfold(&self, is_unfolded: bool, cx: &mut Context<Self>) {
        if let Some(picker) = self.picker(cx) {
            act(&self.host, FilesAct::Unfold(picker.chosen, is_unfolded), cx);
        }
    }

    fn row(
        &self,
        place: usize,
        folder: &DestinationFolder,
        is_chosen: bool,
        words: &Words,
        cx: &App,
    ) -> AnyElement {
        let name = SharedString::from(folder_view::name(&folder.name, words).to_owned());
        let on_fill = theme::color(Token::OnFill, cx);
        let (icon_color, quiet) = if is_chosen {
            (on_fill, on_fill)
        } else {
            (
                theme::color(Token::AccentText, cx),
                cx.theme().muted_foreground,
            )
        };
        let (host, path) = (self.host.clone(), folder.path.clone());
        let (to_unfold, is_unfolded) = (folder.path.clone(), folder.is_unfolded);
        let of_host = self.host.clone();
        let chevron = if is_unfolded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        };
        let chevron = div()
            .id(("unfold", place))
            .test_support()
            .flex_none()
            .size(layout::PART_MARK)
            .flex()
            .items_center()
            .justify_center()
            .when(folder.is_loading, |mark| {
                mark.child(Spinner::new().xsmall().color(quiet))
            })
            .when(!folder.is_loading && !folder.has_none_inside, |mark| {
                mark.child(Icon::new(chevron).xsmall().text_color(quiet))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let unfold = FilesAct::Unfold(to_unfold.clone(), !is_unfolded);
                        act(&of_host, unfold, cx);
                    })
            });
        let depth = u8::try_from(folder.depth).unwrap_or(u8::MAX);
        h_flex()
            .id(("destination", place))
            .role(Role::TreeItem)
            .aria_label(name.clone())
            .aria_selected(is_chosen)
            .aria_expanded(is_unfolded)
            .test_support()
            .flex_none()
            .w_full()
            .h(layout::FOLDER_ROW_HEIGHT)
            .pl(layout::DESTINATION_INDENT * f32::from(depth))
            .pr(layout::GAP)
            .gap(layout::TAG_GAP)
            .rounded(layout::CONTROL_RADIUS)
            .when(is_chosen, |row| {
                row.bg(theme::color(Token::SelectedFill, cx))
                    .text_color(on_fill)
            })
            .child(chevron)
            .child(
                Icon::new(IconName::Folder)
                    .small()
                    .flex_none()
                    .text_color(icon_color),
            )
            .child(div().flex_1().min_w_0().truncate().child(name))
            .on_click(move |_, _, cx| act(&host, FilesAct::PlaceIn(path.clone()), cx))
            .into_any_element()
    }
}

impl Render for DestinationForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = Words(self.desktop.read(cx).state().language);
        let Some(picker) = self.picker(cx) else {
            return v_flex();
        };
        let (one, many, here) = if picker.copies {
            (Text::CopyOneTo, Text::CopyManyTo, Text::CopyHere)
        } else {
            (Text::MoveOneTo, Text::MoveManyTo, Text::MoveHere)
        };
        let title = match picker.count {
            1 => words.copying(one, cx).replace("{name}", &picker.name),
            count => words
                .copying(many, cx)
                .replace("{count}", &count.to_string()),
        };
        let trouble = if picker.goes_into_itself {
            Some(words.get(Text::CannotGoInside).to_owned())
        } else {
            picker.trouble.map(|trouble| match trouble {
                FilesTrouble::InvalidName => words.get(Text::BadFileName).to_owned(),
                trouble => why(trouble, &words),
            })
        };
        let rows = picker.folders.iter().enumerate();
        let rows = rows.map(|(place, folder)| {
            let is_chosen = folder.path == picker.chosen;
            self.row(place, folder, is_chosen, &words, cx)
        });
        let rows: Vec<_> = rows.collect();
        let tree = div()
            .id("destinations")
            .role(Role::Tree)
            .aria_label(words.get(Text::AllowedFoldersHeading))
            .test_support()
            .track_focus(&self.list)
            .key_context(FOLDERS)
            .on_action(cx.listener(|form, _: &FolderUp, _, cx| form.step(false, cx)))
            .on_action(cx.listener(|form, _: &FolderDown, _, cx| form.step(true, cx)))
            .on_action(cx.listener(|form, _: &EnterFolder, _, cx| form.unfold(true, cx)))
            .on_action(cx.listener(|form, _: &LeaveFolder, _, cx| form.unfold(false, cx)))
            .track_scroll(&self.scroll)
            .w_full()
            .h(layout::DESTINATIONS_HEIGHT)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .p(layout::COMPOSER_INSET)
            .rounded(habits(cx).card_radius)
            .bg(cx.theme().background)
            .children(rows);
        let tree = outlined(tree, cx);
        let making = self.making.as_ref().map(|making| {
            Input::new(&making.name)
                .id("new-folder-name")
                .aria_label(words.get(Text::NewFolderName))
        });
        let is_making = making.is_some();
        let host = self.host.clone();
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(&title, layout::BODY_TEXT))
            .child(tree)
            .children(making)
            .children(trouble.map(|trouble| warning(&trouble, cx)))
            .child(
                h_flex()
                    .w_full()
                    .gap(layout::GAP)
                    .child(
                        Button::new("new-folder-there")
                            .plain(cx)
                            .label(words.get(Text::NewFolder))
                            .disabled(is_making)
                            .on_click(cx.listener(|form, _, window, cx| form.make(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("cancel-placing")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .on_click(move |_, _, cx| act(&host, FilesAct::CancelPlacing, cx)),
                    )
                    .child(
                        Button::new("place-here")
                            .main(cx)
                            .label(
                                words.copying(if is_making { Text::NewFolder } else { here }, cx),
                            )
                            .disabled(!is_making && !picker.can_choose)
                            .on_click(cx.listener(|form, _, _, cx| form.confirm(cx))),
                    ),
            )
    }
}

struct OutcomeForm {
    desktop: Entity<Desktop>,
    host: HostId,
    main: FocusHandle,
}

impl OutcomeForm {
    fn main_act(&self, cx: &App) -> Option<FilesAct> {
        let shown = self.desktop.read(cx).state().files_window(&self.host)?;
        let outcome = shown.outcome.as_ref()?;
        if !outcome.can_try_again || outcome.has_partly_deleted() {
            return Some(FilesAct::DismissOutcome);
        }
        (shown.is_reached && !shown.is_read_only).then_some(FilesAct::TryRestAgain)
    }
}

fn what_went(item: &NotDone, words: &Words) -> Option<String> {
    let deleted = item.deleted.filter(|_| item.lost_some())?;
    let told = |one, more, held: Counted| {
        let text = match held.files + held.folders {
            1 => one,
            _ => more,
        };
        words.get(text).replace("{items}", &words.held(held))
    };
    let left = match item.remaining {
        None => words.get(Text::LeftIsUnknown).to_owned(),
        Some(left) if left.is_empty() => words.get(Text::OnlyFolderIsLeft).to_owned(),
        Some(left) => told(Text::OneIsLeft, Text::SomeAreLeft, left),
    };
    let deleted = told(Text::DeletedOneOfIt, Text::DeletedPartOfIt, deleted);
    Some(words.sentences([deleted, left]))
}

fn not_sure(change: FileChange) -> Text {
    match change {
        FileChange::CreateFolder => Text::NotSureFolderMade,
        FileChange::Rename => Text::NotSureRenamed,
        FileChange::Move => Text::NotSureMoved,
        FileChange::Copy => Text::NotSureCopied,
        FileChange::Delete => Text::NotSureDeleted,
        FileChange::Upload | FileChange::Download => Text::NotSureItFinished,
    }
}

impl Render for OutcomeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let Some(shown) = state.files_window(&self.host) else {
            return v_flex();
        };
        let Some(outcome) = shown.outcome.clone() else {
            return v_flex();
        };
        let why_not = match outcome.can_try_again {
            true if !shown.is_reached => {
                let told = words.get(Text::FolderOffline);
                Some(told.replace("{host}", &shown.host_name))
            }
            true if shown.is_read_only => Some(words.get(Text::OnlyViewsSoNoRetry).to_owned()),
            _ => None,
        };
        let unsure = outcome.has_unsure().then_some(Text::NotSureItFinishedTold);
        let done = words.copying(done(outcome.change), cx);
        let title = match &outcome.not_done[..] {
            [only] => words.about(Text::OneItemWasNot, &only.name),
            items => words.counted(Text::ItemsWereNot, items.len()),
        };
        let partly = outcome.partly_deleted();
        let title = match partly {
            Some(folder) => words.about(Text::NotEverythingDeleted, &folder.name),
            None => title.replace("{done}", &done),
        };
        let went = partly.and_then(|folder| what_went(folder, &words));
        let goes_on = outcome.has_partly_deleted();
        let may_have_lost_some = outcome
            .may_be_partly_deleted
            .then_some(Text::FolderPartlyDeleted);
        let told = match outcome.done {
            _ if went.is_some() => None,
            0 if goes_on || may_have_lost_some.is_some() => None,
            0 => Some(words.get(Text::NothingElseChanged).to_owned()),
            count => {
                let told = match count {
                    1 => words.get(Text::OtherWasDone).to_owned(),
                    count => words.counted(Text::OthersWereDone, count),
                };
                Some(told.replace("{done}", &done.to_lowercase()))
            }
        };
        let rows = outcome.not_done.iter().enumerate().map(|(place, item)| {
            let reason = why(item.trouble, &words);
            let went = what_went(item, &words).filter(|_| partly.is_none());
            let heard = [Some(reason.clone()), went.clone()].into_iter().flatten();
            let heard = words.sentences(heard);
            labelled(
                ("not-done", place),
                Role::ListItem,
                format!("{}, {heard}", item.name).into(),
            )
            .flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(item.name.clone()))
                    .children(went.map(|went| small_note(&went, cx))),
            )
            .child(
                div()
                    .flex_none()
                    .max_w_1_2()
                    .text_color(cx.theme().danger)
                    .child(reason),
            )
        });
        let list = div()
            .id("not-done-list")
            .w_full()
            .max_h(layout::NOT_DONE_HEIGHT)
            .flex()
            .flex_col()
            .gap(layout::GAP)
            .overflow_y_scroll()
            .p(layout::WIDE_GAP)
            .rounded(habits(cx).card_radius)
            .bg(cx.theme().group_box)
            .children(rows);
        let list = outlined(list, cx);
        let (to_close, to_try) = (self.host.clone(), self.host.clone());
        let again = outcome.can_try_again.then(|| {
            let again = Button::new("try-files-again");
            let again = match goes_on {
                true => match why_not.is_some() {
                    true => again.plain(cx),
                    false => again.destructive(cx),
                }
                .label(words.get(Text::ContinueDeleting)),
                false => again
                    .main(cx)
                    .track_focus(&self.main)
                    .label(words.one_or_more(
                        Text::TryOneAgain,
                        Text::TryTheseAgain,
                        outcome.to_try_again(),
                    )),
            };
            again
                .disabled(why_not.is_some())
                .on_click(move |_, _, cx| act(&to_try, FilesAct::TryRestAgain, cx))
        });
        let close = Button::new("close-outcome");
        let close = if outcome.can_try_again && !goes_on {
            close.plain(cx)
        } else if goes_on {
            close.plain(cx).track_focus(&self.main)
        } else {
            close.main(cx).track_focus(&self.main)
        };
        let buttons: Div = h_flex()
            .w_full()
            .justify_end()
            .gap(layout::GAP)
            .child(
                close
                    .label(words.get(match goes_on {
                        true => Text::Cancel,
                        false => Text::CloseNotice,
                    }))
                    .on_click(move |_, _, cx| act(&to_close, FilesAct::DismissOutcome, cx)),
            )
            .children(again);
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(&title, layout::BODY_TEXT))
            .children(went.map(|went| said(went, Role::Label)))
            .children(told.map(|told| said(told, Role::Label)))
            .children(may_have_lost_some.map(|told| said(words.get(told), Role::Label)))
            .child(list)
            .children(unsure.map(|told| note(words.get(told), cx)))
            .children(why_not.map(|told| note(&told, cx)))
            .child(buttons)
    }
}
