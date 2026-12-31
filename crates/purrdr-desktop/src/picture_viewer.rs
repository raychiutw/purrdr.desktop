use std::path::PathBuf;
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
    AnyElement, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, FontWeight, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, RenderImage, Rgba, Role,
    ScrollEvent, ScrollHandle, SharedString, Size, Window, anchored, deferred, div, img, point, px,
    size,
};
use purrdr_desktop_core::{
    Desktop, Drawable, FileStage, FileTrouble, HostId, HostPath, HostPicture, PaletteMode, RowId,
    Text, Token,
};

use crate::diagram_card::why_not_drawn;
use crate::drawings::{DrawLook, Drawings, Drawn, HasDrawings, Sharpness};
use crate::file_card::save_as;
use crate::files_parts::on_this_system;
use crate::keys::{
    CloseViewer, FitPicture, NextPicture, PictureDown, PictureUp, PreviousPicture, ZoomPictureIn,
    ZoomPictureOut,
};
use crate::parts::{Words, labelled};
use crate::picture_card::{told, told_too_large, told_trouble};
use crate::pictures::{HasPictures, Look, Pictures};
use crate::system::habits;
use crate::{layout, theme};

pub const CONTEXT: &str = "PictureViewer";
const LARGEST: u32 = 4096;
const LARGEST_FIT: f32 = 2.;
const WHEEL_STEP: f32 = 240.;
const DIAGRAM: Sharpness = Sharpness {
    scale: 8.,
    largest: LARGEST as f32,
};
const ZOOMS: [f32; 9] = [0.5, 0.75, 1., 1.25, 1.75, 2.5, 4., 6., 8.];

pub struct PictureViewer {
    desktop: Entity<Desktop>,
    shown: Shown,
    zoom: f32,
    pictures: Pictures,
    drawings: Drawings,
    not_saved: bool,
    scroll: ScrollHandle,
    held: Option<Point<Pixels>>,
    focus: FocusHandle,
}

pub enum Shown {
    Pictures {
        host: HostId,
        all: Vec<HostPicture>,
        at: usize,
    },
    Diagram(Drawable),
}

impl EventEmitter<DismissEvent> for PictureViewer {}

impl HasPictures for PictureViewer {
    fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }
}

impl HasDrawings for PictureViewer {
    fn drawings(&mut self) -> &mut Drawings {
        &mut self.drawings
    }

    fn has_drawn(&mut self, _: &[RowId]) {}
}

impl PictureViewer {
    pub fn new(
        desktop: Entity<Desktop>,
        shown: Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desktop, |_, _, cx| cx.notify()).detach();
        cx.on_release(|this, cx| {
            this.pictures.clear(cx);
            this.drawings.clear(cx);
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            desktop,
            shown,
            zoom: 1.,
            pictures: Pictures::up_to(LARGEST, LARGEST),
            drawings: Drawings::default(),
            not_saved: false,
            scroll: ScrollHandle::new(),
            held: None,
            focus,
        }
    }

    fn turn(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Shown::Pictures { all, at, .. } = &mut self.shown else {
            return;
        };
        let next = match forward {
            true => (*at + 1 < all.len()).then_some(*at + 1),
            false => at.checked_sub(1),
        };
        if let Some(next) = next {
            *at = next;
            self.fit(cx);
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.desktop.read(cx).state();
        let (words, size) = (Words(state.language), state.text_size);
        match &self.shown {
            Shown::Pictures { host, all, at } => {
                save_as(&HostPath::new(host, all[*at].path.clone()), window, cx);
            }
            Shown::Diagram(diagram) => {
                let diagram = diagram.clone();
                if let DrawLook::Drawn(drawn) =
                    self.drawings.look(&diagram, None, size, DIAGRAM, cx)
                {
                    self.save_drawn(drawn, words.get(Text::Diagram), window, cx);
                }
            }
        }
    }

    fn save_drawn(
        &mut self,
        drawn: Arc<Drawn>,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = dirs::download_dir().or_else(dirs::home_dir);
        let folder = folder.unwrap_or_else(|| PathBuf::from("/"));
        let picked = cx.prompt_for_new_path(&folder, Some(&format!("{name}.png")));
        let paper = Rgba::from(theme::color(Token::SurfaceRaised, cx));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(place))) = picked.await else {
                return;
            };
            let saved = cx
                .background_executor()
                .spawn(async move { drawn.save(paper, &place) })
                .await;
            this.update(cx, |this, cx| {
                this.not_saved = !saved;
                cx.notify();
            })
            .ok();
        })
        .detach();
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
        let view = self.scroll.bounds().size;
        if let Some(next) = next {
            self.zoom_to(next, point(view.width / 2., view.height / 2.), cx);
        }
    }

    fn zoom_to(&mut self, next: f32, middle: Point<Pixels>, cx: &mut Context<Self>) {
        let share = next / self.zoom;
        let offset = self.scroll.offset();
        self.scroll.set_offset(point(
            middle.x - (middle.x - offset.x) * share,
            middle.y - (middle.y - offset.y) * share,
        ));
        self.zoom = next;
        cx.notify();
    }

    fn wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        let moved = event.delta.pixel_delta(layout::BODY_TEXT * 2.).y.as_f32();
        let next = self.zoom * (moved / WHEEL_STEP).exp();
        let next = next.clamp(ZOOMS[0], ZOOMS[ZOOMS.len() - 1]);
        let middle = event.position - self.scroll.bounds().origin;
        self.zoom_to(next, middle, cx);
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

    fn picture(&self, picture: Arc<RenderImage>, real: Size<Pixels>, fits: f32) -> AnyElement {
        let share = fits * self.zoom;
        div()
            .min_w_full()
            .min_h_full()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .child(
                img(picture)
                    .flex_none()
                    .w(real.width * share)
                    .h(real.height * share),
            )
            .into_any_element()
    }

    fn view(&mut self, room: Size<Pixels>, words: &Words, cx: &mut Context<Self>) -> View {
        let state = self.desktop.read(cx).state();
        match &self.shown {
            Shown::Pictures { host, all, at } => {
                let file = HostPath::new(host, all[*at].path.clone());
                let known = state.file(&file).cloned();
                let look = self.pictures.look(&file, known.as_ref(), cx);
                let stage = known.as_ref().map(|known| &known.stage);
                let name = told(&all[*at], &file);
                let place = (all.len() > 1).then(|| {
                    let place = words.get(Text::PlaceAmong);
                    let place = place.replace("{number}", &(at + 1).to_string());
                    place.replace("{count}", &all.len().to_string())
                });
                View {
                    label: match &place {
                        Some(place) => format!("{name}, {place}"),
                        None => name.clone(),
                    },
                    name,
                    below: (all.len() > 1).then(|| format!("{} / {}", at + 1, all.len())),
                    told: match &look {
                        Look::TooLarge(known) => Some(told_too_large(known, words, cx).join(" ")),
                        look => self.told(look, stage, words),
                    },
                    waits: matches!(look, Look::Loading(_)),
                    percent: self.zoom,
                    drawn: match look {
                        Look::Drawn(picture) => {
                            let real = picture.size(0);
                            let real = size(
                                px(i32::from(real.width) as f32),
                                px(i32::from(real.height) as f32),
                            );
                            let fits = fitting(real, room).min(1.);
                            Some(self.picture(picture, real, fits))
                        }
                        _ => None,
                    },
                }
            }
            Shown::Diagram(diagram) => {
                let look = self
                    .drawings
                    .look(diagram, None, state.text_size, DIAGRAM, cx);
                let inset = layout::DIAGRAM_INSET * 2.;
                let room = size(room.width - inset, room.height - inset);
                let name = words.get(Text::Diagram).to_owned();
                let mut percent = self.zoom;
                View {
                    label: format!("{name}: {}", diagram.source()),
                    name,
                    below: Some(words.get(Text::DragAndScroll).to_owned()),
                    waits: matches!(look, DrawLook::Drawing),
                    told: match &look {
                        DrawLook::Drawing => Some(Text::DrawingDiagram),
                        DrawLook::Failed(trouble) => Some(why_not_drawn(diagram, *trouble)),
                        DrawLook::Drawn(_) => self.not_saved.then_some(Text::NotSavedHere),
                    }
                    .map(|told| words.get(told).to_owned()),
                    drawn: match look {
                        DrawLook::Drawn(drawn) => {
                            let fits = fitting(drawn.size, room).min(LARGEST_FIT);
                            percent *= fits;
                            Some(self.picture(drawn.picture.clone(), drawn.size, fits))
                        }
                        _ => None,
                    },
                    percent,
                }
            }
        }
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
            (Look::TooLarge(_), _) => return None,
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

struct View {
    name: String,
    below: Option<String>,
    label: String,
    told: Option<String>,
    waits: bool,
    percent: f32,
    drawn: Option<AnyElement>,
}

fn fitting(real: Size<Pixels>, room: Size<Pixels>) -> f32 {
    (room.width / real.width).min(room.height / real.height)
}

fn ground() -> Hsla {
    theme::color_in(PaletteMode::Dark, Token::SurfaceChat)
}

fn ink() -> Hsla {
    theme::color_in(PaletteMode::Dark, Token::Ink)
}

fn quiet() -> Hsla {
    ink().opacity(0.7)
}

fn round(id: &'static str, icon: impl Into<Icon>, label: &'static str, cx: &App) -> Button {
    let fill = ink().opacity(0.16);
    let look = ButtonCustomVariant::new(cx)
        .color(fill)
        .foreground(ink())
        .hover(ink().opacity(0.28))
        .active(ink().opacity(0.36));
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
        self.pictures.starts_frame();
        let words = Words(self.desktop.read(cx).state().language);
        let whole = window.viewport_size();
        let bar = habits(cx).title_bar_height;
        let room = size(
            whole.width - layout::VIEWER_INSET * 2.,
            whole.height - bar - layout::VIEWER_INSET * 2.,
        );
        let view = self.view(room, &words, cx);
        let turning = match &self.shown {
            Shown::Pictures { all, at, .. } => {
                (all.len() > 1).then_some((*at == 0, at + 1 == all.len()))
            }
            Shown::Diagram(_) => None,
        };
        let is_diagram = matches!(self.shown, Shown::Diagram(_));
        let waits = view.waits;
        let percent = SharedString::from(format!("{:.0}%", view.percent * 100.));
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
                            .child(SharedString::from(view.name)),
                    )
                    .children(view.below.map(|below| {
                        let below = SharedString::from(below);
                        labelled("picture-place", Role::Label, below.clone())
                            .text_size(layout::SMALL_TEXT)
                            .text_color(quiet())
                            .child(below)
                    })),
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
                    words.get(on_this_system(
                        Text::SaveFileAsEllipsis,
                        Text::SaveAsEllipsis,
                        cx,
                    )),
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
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
        let turns = |forward: bool, is_last: bool, cx: &mut Context<Self>| {
            let (id, icon, label) = match forward {
                true => ("next-picture", IconName::ChevronRight, Text::NextPicture),
                false => (
                    "previous-picture",
                    IconName::ChevronLeft,
                    Text::PreviousPicture,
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
        let sides = turning.map(|(first, last)| [turns(false, first, cx), turns(true, last, cx)]);
        let middle = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .id("picture")
                    .map(|place| match is_diagram {
                        true => place
                            .absolute()
                            .inset(layout::VIEWER_INSET)
                            .p(layout::DIAGRAM_INSET)
                            .rounded(layout::CONTROL_RADIUS)
                            .bg(theme::color(Token::SurfaceRaised, cx))
                            .on_scroll(cx.listener(|this, event, _, cx| {
                                this.wheel(event, cx);
                            })),
                        false => place.size_full().p(layout::VIEWER_INSET),
                    })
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
                    .children(view.drawn),
            )
            .children(view.told.map(|told| {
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
                            .bg(ground())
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
            .aria_label(SharedString::from(view.label))
            .test_support()
            .occlude()
            .w(whole.width)
            .h(whole.height)
            .bg(ground())
            .text_color(ink())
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
