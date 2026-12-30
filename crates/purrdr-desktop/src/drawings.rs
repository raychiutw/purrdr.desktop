use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use gpui_kit::{App, Context, Pixels, RenderImage, Rgba, Size, Task, px, size};
use image::{Frame, ImageFormat, RgbImage, RgbaImage};
use purrdr_desktop_core::{DrawOrder, DrawTrouble, Drawable, Drawing, Palette, RowId, TextSize};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::fontdb::Database;
use resvg::usvg::{ImageHrefResolver, Options, Tree};

use crate::{layout, theme};

const MOST_BYTES: usize = 128 * 1024 * 1024;
const FONTS: [&str; 6] = [
    "Helvetica Neue",
    "Segoe UI",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Arial",
];

pub struct Drawn {
    pub picture: Arc<RenderImage>,
    pub size: Size<Pixels>,
    pub baseline: Pixels,
}

#[derive(Clone)]
pub enum DrawLook {
    Drawing,
    Drawn(Arc<Drawn>),
    Failed(DrawTrouble),
}

#[derive(Clone, Copy)]
pub struct Sharpness {
    pub scale: f32,
    pub largest: f32,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    what: Drawable,
    palette: Palette,
    percent: u16,
    scale: u32,
}

struct Kept {
    look: DrawLook,
    rows: Vec<RowId>,
    order: DrawOrder,
    #[expect(dead_code)]
    task: Task<()>,
}

#[derive(Default)]
pub struct Drawings {
    kept: HashMap<Key, Kept>,
    order: Vec<Key>,
}

pub trait HasDrawings: Sized {
    fn drawings(&mut self) -> &mut Drawings;
    fn has_drawn(&mut self, rows: &[RowId]);
}

impl Drawn {
    pub fn save(&self, paper: Rgba, place: &Path) -> bool {
        let Some(shown) = self.picture.as_bytes(0) else {
            return false;
        };
        let mixed = |part: u8, paper: f32, share: f32| {
            (f32::from(part) * share + paper * 255. * (1. - share)).round() as u8
        };
        let pixels = shown.as_chunks::<4>().0.iter().flat_map(|pixel| {
            let share = f32::from(pixel[3]) / 255.;
            [
                mixed(pixel[2], paper.r, share),
                mixed(pixel[1], paper.g, share),
                mixed(pixel[0], paper.b, share),
            ]
        });
        let size = self.picture.size(0);
        let (width, height) = (i32::from(size.width) as u32, i32::from(size.height) as u32);
        RgbImage::from_raw(width, height, pixels.collect())
            .is_some_and(|shown| shown.save_with_format(place, ImageFormat::Png).is_ok())
    }

    fn bytes(&self) -> usize {
        self.picture.as_bytes(0).map_or(0, <[u8]>::len)
    }
}

impl Drawings {
    pub fn look<V: HasDrawings + 'static>(
        &mut self,
        what: &Drawable,
        row: Option<&RowId>,
        text_size: TextSize,
        sharpness: Sharpness,
        cx: &mut Context<V>,
    ) -> DrawLook {
        let key = Key {
            what: what.clone(),
            palette: theme::palette(cx),
            percent: text_size.percent(),
            scale: (sharpness.scale * 100.) as u32,
        };
        if let Some(kept) = self.kept.get_mut(&key) {
            if let Some(row) = row.filter(|row| !kept.rows.contains(row)) {
                kept.rows.push(row.clone());
            }
            return kept.look.clone();
        }
        let letters = layout::BODY_TEXT.as_f32() * f32::from(key.percent) / 100.;
        let (what, palette) = (key.what.clone(), key.palette);
        let order = DrawOrder::default();
        let ordered = order.clone();
        let drawn = cx.background_executor().spawn(async move {
            if matches!(what, Drawable::Diagram(_)) {
                fonts();
            }
            what.draw(palette, letters, &ordered, move |drawing| {
                painted(&drawing, sharpness)
            })
        });
        let known = key.clone();
        let task = cx.spawn(async move |view, cx| {
            let drawn = drawn.await;
            view.update(cx, |view, cx| {
                let rows = view.drawings().keep(&known, drawn, cx);
                view.has_drawn(&rows);
                cx.notify();
            })
            .ok();
        });
        let kept = Kept {
            look: DrawLook::Drawing,
            rows: row.into_iter().cloned().collect(),
            order,
            task,
        };
        self.kept.insert(key, kept);
        DrawLook::Drawing
    }

    fn keep(&mut self, key: &Key, drawn: Result<Drawn, DrawTrouble>, cx: &mut App) -> Vec<RowId> {
        let look = match drawn {
            Ok(drawn) => DrawLook::Drawn(Arc::new(drawn)),
            Err(trouble) => DrawLook::Failed(trouble),
        };
        let Some(kept) = self.kept.get_mut(key) else {
            return Vec::new();
        };
        kept.look = look;
        let rows = kept.rows.clone();
        self.order.push(key.clone());
        while self.order.len() > 1 && self.bytes() > MOST_BYTES {
            let oldest = self.order.remove(0);
            self.let_go(&oldest, cx);
        }
        rows
    }

    fn bytes(&self) -> usize {
        let drawn = self.kept.values().map(|kept| match &kept.look {
            DrawLook::Drawn(drawn) => drawn.bytes(),
            _ => 0,
        });
        drawn.sum()
    }

    pub fn clear(&mut self, cx: &mut App) {
        self.order.clear();
        for key in self.kept.keys().cloned().collect::<Vec<_>>() {
            self.let_go(&key, cx);
        }
    }

    pub fn call_off(&mut self) {
        self.kept.retain(|_, kept| {
            let is_done = !matches!(kept.look, DrawLook::Drawing);
            if !is_done {
                kept.order.call_off();
            }
            is_done
        });
    }

    fn let_go(&mut self, key: &Key, cx: &mut App) {
        let Some(kept) = self.kept.remove(key) else {
            return;
        };
        kept.order.call_off();
        if let DrawLook::Drawn(drawn) = kept.look {
            cx.defer(move |cx| cx.drop_image(drawn.picture.clone(), None));
        }
    }
}

fn fonts() -> Arc<Database> {
    static FOUND: OnceLock<Arc<Database>> = OnceLock::new();
    let found = FOUND.get_or_init(|| {
        let mut fonts = Database::new();
        fonts.load_system_fonts();
        let has = |name: &&str| {
            let mut families = fonts.faces().flat_map(|face| &face.families);
            families.any(|(family, _)| family == name)
        };
        let family = FONTS
            .iter()
            .find(|name| has(name))
            .map(|name| (*name).to_owned());
        let any = || Some(fonts.faces().next()?.families.first()?.0.clone());
        if let Some(family) = family.or_else(any) {
            fonts.set_sans_serif_family(family);
        }
        Arc::new(fonts)
    });
    found.clone()
}

fn painted(drawing: &Drawing, sharpness: Sharpness) -> Option<Drawn> {
    let options = Options {
        font_family: "sans-serif".to_owned(),
        fontdb: match drawing.size {
            Some(_) => Arc::default(),
            None => fonts(),
        },
        image_href_resolver: ImageHrefResolver {
            resolve_string: Box::new(|_, _| None),
            ..ImageHrefResolver::default()
        },
        ..Options::default()
    };
    let tree = Tree::from_str(&drawing.svg, &options).ok()?;
    let real = tree.size();
    let (width, height) = drawing.size.unwrap_or((real.width(), real.height()));
    let scale = sharpness.scale.min(sharpness.largest / width.max(height));
    let mut pixels = Pixmap::new(
        ((width * scale).ceil() as u32).max(1),
        ((height * scale).ceil() as u32).max(1),
    )?;
    let place = Transform::from_scale(width * scale / real.width(), height * scale / real.height());
    resvg::render(&tree, place, &mut pixels.as_mut());
    let colors = pixels.pixels().iter().flat_map(|pixel| {
        let pixel = pixel.demultiply();
        [pixel.blue(), pixel.green(), pixel.red(), pixel.alpha()]
    });
    let shown = RgbaImage::from_raw(pixels.width(), pixels.height(), colors.collect())?;
    Some(Drawn {
        picture: Arc::new(RenderImage::new(vec![Frame::new(shown)])),
        size: size(px(width), px(height)),
        baseline: px(drawing.baseline),
    })
}
