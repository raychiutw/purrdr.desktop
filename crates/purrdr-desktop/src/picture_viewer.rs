use std::sync::Arc;

use gpui_kit::assets::IconName as MoreIcons;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    Disableable as _, FocusTrapElement as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, FontWeight, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Point, RenderImage, Role, ScrollHandle, SharedString,
    Size, Window, anchored, black, deferred, div, img, point, px, size, white,
};
use purrdr_desktop_core::{Desktop, FileStage, FileTrouble, HostId, HostPath, HostPicture, Text};

use crate::file_card::save_as;
use crate::keys::{
    CloseViewer, FitPicture, NextPicture, PictureDown, PictureUp, PreviousPicture, ZoomPictureIn,
    ZoomPictureOut,
};
use crate::layout;
use crate::parts::{Words, labelled};
use crate::picture_card::{told, told_trouble};
use crate::pictures::{HasPictures, Look, Pictures};
use crate::system::habits;

pub const CONTEXT: &str = "PictureViewer";
const LARGEST: u32 = 4096;
const ZOOMS: [f32; 9] = [0.5, 0.75, 1., 1.25, 1.75, 2.5, 4., 6., 8.];

pub struct PictureViewer {
    desktop: Entity<Desktop>,
    host: HostId,
    shown: Vec<HostPicture>,
    at: usize,
    zoom: f32,
    pictures: Pictures,
    scroll: ScrollHandle,
    held: Option<Point<Pixels>>,
    focus: FocusHandle,
}

impl EventEmitter<DismissEvent> for PictureViewer {}

impl HasPictures for PictureViewer {
    fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }
}

impl PictureViewer {
    pub fn new(
        desktop: Entity<Desktop>,
        host: HostId,
        shown: Vec<HostPicture>,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        cx.on_release(|this, cx| this.pictures.clear(cx)).detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            desktop,
            host,
            shown,
            at,
            zoom: 1.,
            pictures: Pictures::up_to(LARGEST, LARGEST),
            scroll: ScrollHandle::new(),
            held: None,
            focus,
        }
    }

    fn file(&self) -> HostPath {
        HostPath::new(&self.host, self.shown[self.at].path.clone())
    }

    fn turn(&mut self, forward: bool, cx: &mut Context<Self>) {
        let next = match forward {
            true => (self.at + 1 < self.shown.len()).then_some(self.at + 1),
            false => self.at.checked_sub(1),
        };
        if let Some(next) = next {
            self.at = next;
            self.fit(cx);
        }
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        self.zoom = 1.;
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    fn zoom(&mut self, larger: bool, cx: &mut Context<Self>) {
        let next = match larger {
            true => ZOOMS.into_iter().find(|zoom| *zoom > self.zoom),
            false => ZOOMS.into_iter().rfind(|zoom| *zoom < self.zoom),
        };
        let Some(next) = next else {
            return;
        };
        let view = self.scroll.bounds().size;
        let middle = point(view.width / 2., view.height / 2.);
        let share = next / self.zoom;
        let offset = self.scroll.offset();
        self.scroll.set_offset(point(
            middle.x - (middle.x - offset.x) * share,
            middle.y - (middle.y - offset.y) * share,
        ));
        self.zoom = next;
        cx.notify();
    }

    fn move_by(&self, by: Point<Pixels>, cx: &mut Context<Self>) {
        let most = self.scroll.max_offset();
        let offset = self.scroll.offset() + by;
        self.scroll.set_offset(point(
            offset.x.clamp(-most.x, px(0.)),
            offset.y.clamp(-most.y, px(0.)),
        ));
        cx.notify();
    }

    fn picture(&self, picture: &Arc<RenderImage>, room: Size<Pixels>) -> impl IntoElement + use<> {
        let real = picture.size(0);
        let real = size(
            px(i32::from(real.width) as f32),
            px(i32::from(real.height) as f32),
        );
        let fits = (room.width / real.width)
            .min(room.height / real.height)
            .min(1.);
        let share = fits * self.zoom;
        div()
            .min_w_full()
            .min_h_full()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(
                img(picture.clone())
                    .flex_none()
                    .w(real.width * share)
                    .h(real.height * share),
            )
    }

    fn told(&self, look: &Look, stage: Option<&FileStage>, words: &Words) -> Option<String> {
        let trouble = match (look, stage) {
            (Look::Drawn(_), Some(FileStage::Saved)) => {
                return Some(words.get(Text::FileSaved).to_owned());
            }
            (Look::Drawn(_), Some(FileStage::Failed(trouble))) => *trouble,
            (Look::Drawn(_), _) => return None,
            (Look::Loading(_), _) => return Some(words.get(Text::LoadingPicture).to_owned()),
            (Look::Failed(trouble), _) => *trouble,
        };
        Some(match trouble {
            FileTrouble::NotSaved => words.get(Text::NotSavedHere).to_owned(),
            _ if matches!(look, Look::Drawn(_)) && !trouble.stays() => {
                words.get(Text::DownloadFailed).to_owned()
            }
            _ => told_trouble(trouble, words),
        })
    }
}

fn quiet() -> Hsla {
    white().opacity(0.7)
}

fn round(id: &'static str, icon: impl Into<Icon>, label: &'static str, cx: &App) -> Button {
    let fill = white().opacity(0.16);
    let look = ButtonCustomVariant::new(cx)
        .color(fill)
        .foreground(white())
        .hover(white().opacity(0.28))
        .active(white().opacity(0.36));
    Button::new(id)
        .custom(look)
        .flex_none()
        .p_0()
        .size(layout::VIEWER_BUTTON)
        .rounded_full()
        .icon(icon)
        .accessibility_label(label)
        .tooltip(label)
}

impl Render for PictureViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let file = self.file();
        let state = self.desktop.read(cx).state();
        let words = Words(state.language);
        let known = state.file(&file).cloned();
        let look = self.pictures.look(&file, known.as_ref(), cx);
        let told_now = self.told(&look, known.as_ref().map(|known| &known.stage), &words);
        let whole = window.viewport_size();
        let bar = habits(cx).title_bar_height;
        let room = size(
            whole.width - layout::VIEWER_INSET * 2.,
            whole.height - bar - layout::VIEWER_INSET * 2.,
        );
        let name = SharedString::from(told(&self.shown[self.at], &file));
        let many = self.shown.len() > 1;
        let place = words
            .get(Text::PlaceAmong)
            .replace("{number}", &(self.at + 1).to_string())
            .replace("{count}", &self.shown.len().to_string());
        let label = match many {
            true => format!("{name}, {place}"),
            false => name.to_string(),
        };
        let percent = SharedString::from(format!("{:.0}%", self.zoom * 100.));
        let top = h_flex()
            .flex_none()
            .w_full()
            .h(bar)
            .pl(habits(cx).title_bar_start)
            .pr(layout::TITLE_BAR_END)
            .gap(layout::GAP)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.clone()),
                    )
                    .when(many, |title| {
                        title.child(
                            div()
                                .text_size(layout::SMALL_TEXT)
                                .text_color(quiet())
                                .child(SharedString::from(place)),
                        )
                    }),
            )
            .child(
                round("zoom-out", IconName::Minus, words.get(Text::ZoomOut), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(false, cx))),
            )
            .child(
                labelled("zoom", Role::Status, percent.clone())
                    .min_w(layout::DIGIT_WIDTH)
                    .text_center()
                    .child(percent),
            )
            .child(
                round("zoom-in", IconName::Plus, words.get(Text::ZoomIn), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(true, cx))),
            )
            .child(
                round(
                    "save-picture",
                    MoreIcons::Download,
                    words.get(Text::SaveFileAsEllipsis),
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| save_as(&this.file(), window, cx))),
            )
            .child(
                round(
                    "close-viewer",
                    IconName::Close,
                    words.get(Text::CloseViewer),
                    cx,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            );
        let drawn = match &look {
            Look::Drawn(picture) => Some(self.picture(picture, room)),
            _ => None,
        };
        let waits = matches!(look, Look::Loading(_));
        let turns = |forward: bool, cx: &mut Context<Self>| {
            let (id, icon, label, is_last) = match forward {
                true => (
                    "next-picture",
                    IconName::ChevronRight,
                    Text::NextPicture,
                    self.at + 1 == self.shown.len(),
                ),
                false => (
                    "previous-picture",
                    IconName::ChevronLeft,
                    Text::PreviousPicture,
                    self.at == 0,
                ),
            };
            let button = round(id, icon, words.get(label), cx)
                .disabled(is_last)
                .on_click(cx.listener(move |this, _, _, cx| this.turn(forward, cx)));
            h_flex()
                .absolute()
                .top_0()
                .bottom_0()
                .map(|side| match forward {
                    true => side.right(layout::GUIDE_GAP),
                    false => side.left(layout::GUIDE_GAP),
                })
                .child(button)
        };
        let sides = many.then(|| [turns(false, cx), turns(true, cx)]);
        let middle = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("picture")
                    .size_full()
                    .p(layout::VIEWER_INSET)
                    .overflow_scroll()
                    .track_scroll(&self.scroll)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _, _| {
                            this.held = Some(event.position);
                        }),
                    )
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.held = None),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                        let last = this.held.filter(|_| event.dragging());
                        this.held = last.map(|_| event.position);
                        if let Some(last) = last {
                            this.move_by(event.position - last, cx);
                        }
                    }))
                    .children(drawn),
            )
            .children(told_now.map(|told| {
                let told = SharedString::from(told);
                h_flex()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(layout::VIEWER_INSET)
                    .justify_center()
                    .child(
                        labelled("viewer-told", Role::Status, told.clone())
                            .flex()
                            .items_center()
                            .gap(layout::GAP)
                            .px(layout::WIDE_GAP)
                            .py(layout::TIGHT_GAP)
                            .rounded(layout::BUBBLE_RADIUS)
                            .bg(black())
                            .text_color(quiet())
                            .when(waits, |told| {
                                told.child(Spinner::new().xsmall().color(quiet()))
                            })
                            .child(told),
                    )
            }))
            .children(sides.into_iter().flatten());
        let step = layout::VIEWER_STEP;
        let page = v_flex()
            .id("picture-viewer")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .role(Role::Dialog)
            .aria_label(SharedString::from(label))
            .test_support()
            .occlude()
            .w(whole.width)
            .h(whole.height)
            .bg(black())
            .text_color(white())
            .text_size(layout::BODY_TEXT)
            .on_action(cx.listener(|_, _: &CloseViewer, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|this, _: &NextPicture, _, cx| this.turn(true, cx)))
            .on_action(cx.listener(|this, _: &PreviousPicture, _, cx| this.turn(false, cx)))
            .on_action(cx.listener(|this, _: &ZoomPictureIn, _, cx| this.zoom(true, cx)))
            .on_action(cx.listener(|this, _: &ZoomPictureOut, _, cx| this.zoom(false, cx)))
            .on_action(cx.listener(|this, _: &FitPicture, _, cx| this.fit(cx)))
            .on_action(cx.listener(move |this, _: &PictureUp, _, cx| {
                this.move_by(point(px(0.), step), cx);
            }))
            .on_action(cx.listener(move |this, _: &PictureDown, _, cx| {
                this.move_by(point(px(0.), -step), cx);
            }))
            .child(top)
            .child(middle)
            .focus_trap("picture-viewer", &self.focus);
        deferred(anchored().position(Point::default()).child(page)).with_priority(1)
    }
}
