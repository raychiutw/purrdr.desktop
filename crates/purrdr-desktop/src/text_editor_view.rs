use std::time::Duration;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::component::button::Button;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, Role, SharedString, Subscription,
    Task, Window, div, relative,
};
use purrdr_desktop_core::{
    Action, Desktop, EditorAct, EditorAnswer, EditorId, EditorQuestion, FilesTrouble, LineEnding,
    Text, TextEditor, Token, Typed, told_file_size,
};

use crate::controls::{ButtonLook as _, tool_button};
use crate::dialogs::OpensDialogs as _;
use crate::files_parts::why;
use crate::files_window::choose_where_to_save;
use crate::parts::{Words, heading, labelled, note, over_the_top, small_trouble, title_bar};
use crate::system::habits;
use crate::system_panels::{Answer, Question};
use crate::work_windows::{self, WorkWindow};
use crate::{app, layout, theme};

pub const CONTEXT: &str = "TextEditor";
const TELLS_IT_WAS_SAVED: Duration = Duration::from_secs(4);

pub struct TextEditorView {
    desktop: Entity<Desktop>,
    id: EditorId,
    title: String,
    is_changed: bool,
    text: Entity<TextareaState>,
    revision: u64,
    was_saving: bool,
    path: String,
    told: Option<(Told, Task<()>)>,
    question: Option<EditorQuestion>,
    form: Option<DialogId>,
    _typed: Subscription,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    Saved,
    SavedAs,
}

fn act(id: EditorId, act: EditorAct, cx: &mut App) {
    app::apply_later(Action::OnEditor(id, act), cx);
}

impl TextEditorView {
    pub fn new(
        desktop: Entity<Desktop>,
        id: EditorId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = cx.new(|cx| TextareaState::new(window, cx));
        let typed = cx.subscribe(&text, |this, text, event, cx| {
            if matches!(event, InputEvent::Change) {
                let typed = Typed::new(text.read(cx).value().as_str());
                act(this.id, EditorAct::Write(typed), cx);
            }
        });
        cx.observe_in(&desktop, window, |this, _, window, cx| {
            this.changed(window, cx);
        })
        .detach();
        work_windows::follow(WorkWindow::Editor(id), window, cx);
        text.update(cx, |text, cx| text.focus(window, cx));
        let mut this = Self {
            desktop,
            id,
            title: String::new(),
            is_changed: false,
            text,
            revision: 0,
            was_saving: false,
            path: String::new(),
            told: None,
            question: None,
            form: None,
            _typed: typed,
        };
        this.changed(window, cx);
        this
    }

    fn shown(&self, cx: &App) -> Option<TextEditor> {
        self.desktop.read(cx).state().editor(self.id).cloned()
    }

    fn words(&self, cx: &App) -> Words {
        Words(self.desktop.read(cx).state().language)
    }

    pub fn save(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        act(self.id, EditorAct::Save, cx);
    }

    pub fn save_as(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        act(self.id, EditorAct::StartSavingAs, cx);
    }

    fn changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown(cx) else {
            return;
        };
        let words = self.words(cx);
        let title = title(&shown, &words, cx);
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
        if std::mem::replace(&mut self.is_changed, shown.is_changed) != shown.is_changed {
            window.set_window_edited(shown.is_changed);
        }
        if shown.revision != self.revision {
            self.revision = shown.revision;
            let text = shown.text.to_string();
            self.text
                .update(cx, |kept, cx| kept.set_value(text, window, cx));
        }
        self.keep_news(&shown, cx);
        if std::mem::replace(&mut self.question, shown.question) != shown.question
            && let Some(question) = shown.question
        {
            ask(question, &shown, &words, window, cx);
        }
        self.keep_form(&shown, window, cx);
        cx.notify();
    }

    fn keep_news(&mut self, shown: &TextEditor, cx: &mut Context<Self>) {
        let was_saving = std::mem::replace(&mut self.was_saving, shown.is_saving);
        let has_moved = shown.path != self.path && !self.path.is_empty();
        self.path.clone_from(&shown.path);
        if shown.is_saving || shown.not_saved.is_some() || shown.question.is_some() {
            self.told = None;
        } else if was_saving && shown.saving_as.is_none() {
            let told = if has_moved {
                Told::SavedAs
            } else {
                Told::Saved
            };
            let seen = cx.background_executor().timer(TELLS_IT_WAS_SAVED);
            let clears = cx.spawn(async move |this, cx| {
                seen.await;
                this.update(cx, |this, cx| {
                    this.told = None;
                    cx.notify();
                })
                .ok();
            });
            self.told = Some((told, clears));
        }
    }

    fn keep_form(&mut self, shown: &TextEditor, window: &mut Window, cx: &mut Context<Self>) {
        match (&shown.saving_as, self.form) {
            (None, Some(form)) => {
                window.close_dialog_by_id(form, cx);
                self.form = None;
                self.text.update(cx, |text, cx| text.focus(window, cx));
            }
            (Some(saving), None) => {
                let (desktop, id) = (self.desktop.clone(), self.id);
                let name = saving.name.clone();
                let form = cx.new(|cx| SaveAsForm::new(desktop, id, name, window, cx));
                self.form = Some(window.show_dialog(cx, move |dialog, _, _| {
                    let answered = form.clone();
                    dialog
                        .w(layout::DIALOG_WIDTH)
                        .centered()
                        .close_button(false)
                        .overlay_closable(false)
                        .on_ok(move |_, _, cx| {
                            answered.update(cx, |form, cx| form.save(cx));
                            false
                        })
                        .on_cancel(move |_, _, cx| {
                            act(id, EditorAct::CancelSavingAs, cx);
                            false
                        })
                        .child(form.clone())
                }));
            }
            _ => {}
        }
    }
}

fn title(shown: &TextEditor, words: &Words, cx: &App) -> String {
    match (shown.is_changed, habits(cx).mac_look) {
        (false, _) => shown.name.clone(),
        (true, true) => words.about(Text::EditedName, &shown.name),
        (true, false) => format!("*{}", shown.name),
    }
}

fn ask(
    question: EditorQuestion,
    shown: &TextEditor,
    words: &Words,
    window: &mut Window,
    cx: &mut App,
) {
    let id = shown.id;
    match question {
        EditorQuestion::HostChanged => Question::new(
            words.about(Text::HostFileWasChanged, &shown.name),
            words.get(Text::HostFileWasChangedTold),
            words.asking(Text::SaveTextAsEllipsis, cx),
        )
        .or(words.get(Text::Cancel))
        .ask_among_three(
            words.asking(Text::ReloadEllipsis, cx),
            window,
            cx,
            move |answer, _, cx| {
                let next = match answer {
                    Answer::Yes => EditorAct::StartSavingAs,
                    Answer::Other => EditorAct::Reload,
                    Answer::No => EditorAct::Answer(EditorAnswer::Cancel),
                };
                act(id, next, cx);
            },
        ),
        EditorQuestion::SaveBeforeClosing => Question::new(
            words.about(Text::AskToSaveChanges, &shown.name),
            words.get(Text::AskToSaveChangesTold),
            words.get(Text::Save),
        )
        .or(words.get(Text::Cancel))
        .other_destructive()
        .ask_among_three(
            words.get(Text::DontSave),
            window,
            cx,
            move |answer, _, cx| {
                let answer = match answer {
                    Answer::Yes => EditorAnswer::Save,
                    Answer::Other => EditorAnswer::Discard,
                    Answer::No => EditorAnswer::Cancel,
                };
                act(id, EditorAct::Answer(answer), cx);
            },
        ),
        EditorQuestion::DiscardToReload => {
            Question::new(
                words.get(Text::AskToDiscardAndReload),
                words.get(Text::AskToDiscardAndReloadTold),
                words.get(Text::Reload),
            )
            .or(words.get(Text::Cancel))
            .destructive()
            .ask_either(window, cx, move |discards, _, cx| {
                let answer = if discards {
                    EditorAnswer::Discard
                } else {
                    EditorAnswer::Cancel
                };
                act(id, EditorAct::Answer(answer), cx);
            });
        }
    }
}

struct Banner {
    icon: Icon,
    color: Hsla,
    title: String,
    told: Option<String>,
    is_trouble: bool,
    button: Option<Button>,
}

impl Banner {
    fn element(self, cx: &App) -> Div {
        let label = match &self.told {
            Some(told) => format!("{} {told}", self.title),
            None => self.title.clone(),
        };
        h_flex()
            .flex_none()
            .w_full()
            .gap(layout::GAP)
            .px(layout::TERMINAL_INSET)
            .py(layout::GAP)
            .bg(cx.theme().group_box)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(self.icon.small().flex_none().text_color(self.color))
            .child(
                labelled("editor-banner", Role::Status, label.into())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(self.is_trouble, |title| title.text_color(self.color))
                            .child(self.title),
                    )
                    .children(
                        self.told
                            .map(|told| div().text_color(cx.theme().muted_foreground).child(told)),
                    ),
            )
            .children(self.button)
    }
}

fn button(
    id: &'static str,
    label: impl Into<SharedString>,
    editor: EditorId,
    wanted: EditorAct,
    cx: &App,
) -> Button {
    Button::new(id)
        .plain(cx)
        .small()
        .label(label)
        .on_click(move |_, _, cx| act(editor, wanted.clone(), cx))
}

fn banner(shown: &TextEditor, told: Option<Told>, words: &Words, cx: &App) -> Option<Banner> {
    let (quiet, danger) = (cx.theme().muted_foreground, cx.theme().danger);
    let caution = theme::color(Token::StatusNeedsYou, cx);
    let save_as = || {
        let label = words.asking(Text::SaveTextAsEllipsis, cx);
        button(
            "save-elsewhere",
            label,
            shown.id,
            EditorAct::StartSavingAs,
            cx,
        )
    };
    let again = |label| {
        button(
            "save-again",
            words.get(label),
            shown.id,
            EditorAct::Save,
            cx,
        )
    };
    if let Some(trouble) = shown.not_saved {
        return Some(match trouble {
            FilesTrouble::Unsure => Banner {
                icon: IconName::TriangleAlert.into(),
                color: caution,
                title: words.get(Text::NotSureItWasSaved).to_owned(),
                told: Some(words.get(Text::NotSureItWasSavedTold).to_owned()),
                is_trouble: false,
                button: Some(button(
                    "check-host",
                    words.get(Text::CheckWhatIsThere),
                    shown.id,
                    EditorAct::Check,
                    cx,
                )),
            },
            FilesTrouble::Gone => Banner {
                icon: IconName::TriangleAlert.into(),
                color: caution,
                title: words.about(Text::FileGoneWhileEditing, &shown.name),
                told: Some(words.asking(Text::FileGoneWhileEditingTold, cx)),
                is_trouble: false,
                button: Some(save_as()),
            },
            FilesTrouble::Offline => Banner {
                icon: MoreIcons::WifiOff.into(),
                color: caution,
                title: words.about(Text::OfflineCannotSave, &shown.host_name),
                told: Some(words.get(Text::OfflineCannotSaveTold).to_owned()),
                is_trouble: false,
                button: shown.is_reached.then(|| again(Text::TryAgain)),
            },
            trouble => Banner {
                icon: IconName::TriangleAlert.into(),
                color: danger,
                title: words.about(Text::FileNotSaved, &shown.name),
                told: Some(match trouble {
                    FilesTrouble::Interrupted | FilesTrouble::Failed => {
                        words.get(Text::FileNotSavedTold).to_owned()
                    }
                    trouble => why(trouble, words),
                }),
                is_trouble: true,
                button: Some(again(Text::TryAgain)),
            },
        });
    }
    if shown.is_read && shown.is_read_only {
        return Some(Banner {
            icon: MoreIcons::Lock.into(),
            color: quiet,
            title: words.get(Text::ReadOnlyCannotEdit).to_owned(),
            told: None,
            is_trouble: false,
            button: None,
        });
    }
    if shown.is_read && !shown.is_reached {
        return Some(Banner {
            icon: MoreIcons::WifiOff.into(),
            color: caution,
            title: words.about(Text::OfflineCannotSave, &shown.host_name),
            told: Some(words.get(Text::OfflineCannotSaveTold).to_owned()),
            is_trouble: false,
            button: None,
        });
    }
    if let Some(trouble) = shown.trouble.filter(|_| shown.is_read) {
        return Some(match trouble {
            FilesTrouble::Gone => Banner {
                icon: IconName::TriangleAlert.into(),
                color: caution,
                title: words.about(Text::FileGoneWhileEditing, &shown.name),
                told: Some(words.asking(Text::FileGoneWhileEditingTold, cx)),
                is_trouble: false,
                button: Some(save_as()),
            },
            trouble => Banner {
                icon: IconName::TriangleAlert.into(),
                color: danger,
                title: words.get(Text::CouldNotRead).to_owned(),
                told: Some(why(trouble, words)),
                is_trouble: true,
                button: None,
            },
        });
    }
    let good = theme::color(Token::AccentText, cx);
    let (title, told) = match told? {
        Told::Saved => (words.get(Text::TextSaved).to_owned(), None),
        Told::SavedAs => (
            words.about(Text::SavedAsNew, &shown.name),
            Some(words.get(Text::NowEditingTheNew).to_owned()),
        ),
    };
    Some(Banner {
        icon: IconName::Check.into(),
        color: good,
        title,
        told,
        is_trouble: false,
        button: None,
    })
}

fn instead(shown: &TextEditor, words: &Words, cx: &App) -> Div {
    let page = v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .px(layout::PAGE_INSET);
    let Some(trouble) = shown.trouble else {
        let told = if shown.is_reached {
            words.get(Text::OpeningFile).to_owned()
        } else {
            words.about(Text::NameOffline, &shown.host_name)
        };
        return page.child(
            h_flex()
                .gap(layout::GAP)
                .when(shown.is_reached, |shown| {
                    let quiet = cx.theme().muted_foreground;
                    shown.child(Spinner::new().small().color(quiet))
                })
                .child(note(&told, cx)),
        );
    };
    let only_downloads = matches!(
        trouble,
        FilesTrouble::TextTooLarge { .. } | FilesTrouble::TooLarge { .. } | FilesTrouble::NotText
    );
    let title = match trouble {
        FilesTrouble::Gone => words.about(Text::FileGoneWhileEditing, &shown.name),
        _ => words.about(Text::CannotEdit, &shown.name),
    };
    let told = match trouble {
        FilesTrouble::TextTooLarge { size } | FilesTrouble::TooLarge { size } => Some(match size {
            Some(size) => words
                .get(Text::TooLargeToEditAt)
                .replace("{size}", &told_file_size(size)),
            None => words.get(Text::TooLargeToEdit).to_owned(),
        }),
        FilesTrouble::NotText => Some(words.get(Text::NotTextToEdit).to_owned()),
        FilesTrouble::Gone => None,
        trouble => Some(why(trouble, words)),
    };
    let next = if only_downloads {
        let (host, path) = (shown.host.clone(), shown.path.clone());
        let download = Button::new("download-instead")
            .plain(cx)
            .label(words.asking(Text::DownloadEllipsis, cx))
            .on_click(move |_, _, cx| {
                let desktop = app::desktop(cx);
                if desktop.read(cx).state().files_window(&host).is_some() {
                    choose_where_to_save(host.clone(), vec![path.clone()], cx);
                } else {
                    app::apply_later(Action::ShowInFiles(host.clone(), path.clone()), cx);
                }
            });
        Some(download)
    } else {
        let again = words.get(Text::TryAgain);
        let again = button("read-again", again, shown.id, EditorAct::Reload, cx);
        (trouble != FilesTrouble::Gone).then_some(again)
    };
    page.child(
        v_flex()
            .max_w(layout::EMPTY_PAGE_WIDTH)
            .items_center()
            .text_center()
            .gap(layout::GAP)
            .child(
                Icon::new(IconName::Info)
                    .large()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(heading(&title, layout::BODY_TEXT))
            .children(told.map(|told| note(&told, cx)))
            .children(next),
    )
}

fn ending(shown: &TextEditor, words: &Words) -> &'static str {
    match shown.ending {
        LineEnding::Lf => "LF",
        LineEnding::Crlf => "CRLF",
        LineEnding::Mixed => words.get(Text::MixedEndings),
    }
}

impl Render for TextEditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        app::show_what_can_be_copied(None, window, cx);
        work_windows::looks_like(&WorkWindow::Editor(self.id), window, cx);
        let words = self.words(cx);
        let frame = div()
            .relative()
            .size_full()
            .key_context(CONTEXT)
            .bg(cx.theme().background)
            .text_size(layout::BODY_TEXT);
        let Some(shown) = self.shown(cx) else {
            return frame;
        };
        let place = words.get(Text::FileFolderOnHost);
        let place = place
            .replace("{host}", &shown.host_name)
            .replace("{folder}", &shown.folder);
        let name = SharedString::from(self.title.clone());
        let save = tool_button(
            Button::new("save-text")
                .label(words.get(Text::Save))
                .disabled(!shown.can_save())
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            cx,
        );
        let title = h_flex()
            .flex_1()
            .min_w_0()
            .gap(layout::GAP)
            .pl(layout::GAP)
            .pr(layout::WIDE_GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        labelled("editor-title", Role::Heading, name.clone())
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(layout::SMALL_TEXT)
                            .text_color(cx.theme().muted_foreground)
                            .child(place),
                    ),
            )
            .when(shown.is_saving, |title| {
                title.child(Spinner::new().small().color(cx.theme().muted_foreground))
            })
            .child(save.flex_none());
        let told = self.told.as_ref().map(|(told, _)| *told);
        let content = if shown.is_read {
            let written = Textarea::new(&self.text)
                .aria_label(words.about(Text::FileContents, &shown.name))
                .appearance(false)
                .bordered(false)
                .readonly(!shown.can_edit())
                .h(relative(1.))
                .px(layout::TERMINAL_INSET)
                .py(layout::WIDE_GAP)
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(layout::BODY_TEXT);
            div().size_full().child(written).into_any_element()
        } else {
            instead(&shown, &words, cx).into_any_element()
        };
        let about = shown.is_read.then(|| about(&shown, &words, cx));
        let banner = banner(&shown, told, &words, cx);
        frame
            .child(
                v_flex()
                    .size_full()
                    .pt(habits(cx).title_bar_height)
                    .children(banner.map(|banner| banner.element(cx)))
                    .child(div().flex_1().min_h_0().w_full().child(content))
                    .children(about),
            )
            .child(over_the_top(
                title_bar(title, cx)
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .on_close_window(|_, window, cx| work_windows::close(window, cx)),
            ))
    }
}

fn about(shown: &TextEditor, words: &Words, cx: &App) -> AnyElement {
    let told = words.get(Text::FileFormat);
    let told = told
        .replace("{ending}", ending(shown, words))
        .replace("{size}", &told_file_size(shown.size));
    h_flex()
        .flex_none()
        .w_full()
        .h(layout::FILES_BAR_HEIGHT)
        .justify_center()
        .border_t_1()
        .border_color(cx.theme().border)
        .text_size(layout::SMALL_TEXT)
        .text_color(cx.theme().muted_foreground)
        .child(labelled("file-format", Role::Status, told.clone().into()).child(told))
        .into_any_element()
}

struct SaveAsForm {
    desktop: Entity<Desktop>,
    id: EditorId,
    name: Entity<InputState>,
}

impl SaveAsForm {
    fn new(
        desktop: Entity<Desktop>,
        id: EditorId,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        let stem = name.rfind('.').filter(|at| *at > 0).unwrap_or(name.len());
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        cx.observe(&name, |_, _, cx| cx.notify()).detach();
        name.update(cx, |name, cx| {
            name.focus(window, cx);
            name.set_selected_range(0..stem, cx);
        });
        Self { desktop, id, name }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let name = Typed::new(self.name.read(cx).value().as_str());
        act(self.id, EditorAct::SaveAs(name), cx);
    }
}

impl Render for SaveAsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let saving = state.editor(self.id);
        let saving = saving.and_then(|editor| editor.saving_as.clone());
        let is_under_way = saving.as_ref().is_some_and(|saving| saving.is_under_way);
        let trouble = saving.and_then(|saving| saving.trouble);
        let trouble = trouble.map(|trouble| small_trouble(&why(trouble, &words), cx));
        let is_blank = self.name.read(cx).value().trim().is_empty();
        let id = self.id;
        v_flex()
            .w_full()
            .gap(layout::WIDE_GAP)
            .text_size(layout::BODY_TEXT)
            .child(heading(words.get(Text::SaveAsTitle), layout::BASE_TEXT))
            .child(
                Input::new(&self.name)
                    .id("save-as-name")
                    .aria_label(words.get(Text::FileName))
                    .disabled(is_under_way),
            )
            .children(trouble)
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(layout::GAP)
                    .when(is_under_way, |row| {
                        row.child(Spinner::new().small().color(cx.theme().muted_foreground))
                    })
                    .child(
                        Button::new("cancel")
                            .plain(cx)
                            .label(words.get(Text::Cancel))
                            .disabled(is_under_way)
                            .on_click(move |_, _, cx| act(id, EditorAct::CancelSavingAs, cx)),
                    )
                    .child(
                        Button::new("ok")
                            .main(cx)
                            .label(words.get(Text::Save))
                            .disabled(is_blank || is_under_way)
                            .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                    ),
            )
    }
}
