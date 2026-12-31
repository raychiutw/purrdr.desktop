use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::sync::Arc;

use gpui_kit::{App, Context, RenderImage, Task};
use image::metadata::Orientation;
use image::{DynamicImage, Frame, ImageDecoder as _, ImageReader, Limits};
use purrdr_desktop_core::{Action, FileAct, FileStage, FileTrouble, HostFile, HostPath};

use crate::app;

const WIDEST: u32 = 20_000;
const MOST_MEMORY: u64 = 512 * 1024 * 1024;
const MOST_KEPT: usize = 40;
const HEIF_BRANDS: [&[u8; 4]; 8] = [
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1",
];

pub enum Look {
    Loading(Option<HostFile>),
    Drawn(Arc<RenderImage>),
    Failed(FileTrouble),
    TooLarge(HostFile),
}

enum Drawn {
    Drawing(#[expect(dead_code)] Task<()>),
    Done(Arc<RenderImage>),
    Broken,
}

pub struct Pictures {
    largest: (u32, u32),
    drawn: HashMap<HostPath, Drawn>,
    order: Vec<HostPath>,
    looked_at: HashSet<HostPath>,
}

pub trait HasPictures: Sized {
    fn pictures(&mut self) -> &mut Pictures;
}

impl Pictures {
    pub fn up_to(width: u32, height: u32) -> Self {
        Self {
            largest: (width, height),
            drawn: HashMap::new(),
            order: Vec::new(),
            looked_at: HashSet::new(),
        }
    }

    pub fn is_broken(&self, file: &HostPath) -> bool {
        matches!(self.drawn.get(file), Some(Drawn::Broken))
    }

    pub fn starts_frame(&mut self) {
        self.looked_at.clear();
    }

    pub fn look<V: HasPictures + 'static>(
        &mut self,
        file: &HostPath,
        known: Option<&HostFile>,
        cx: &mut Context<V>,
    ) -> Look {
        self.looked_at.insert(file.clone());
        match self.drawn.get(file) {
            Some(Drawn::Done(picture)) => return Look::Drawn(picture.clone()),
            Some(Drawn::Broken) => return Look::Failed(FileTrouble::Unreadable),
            Some(Drawn::Drawing(_)) => return Look::Loading(known.cloned()),
            None => {}
        }
        let Some(known) = known else {
            app::apply_later(Action::OnFile(file.clone(), FileAct::Show), cx);
            return Look::Loading(None);
        };
        if known.too_large.is_some() {
            return Look::TooLarge(known.clone());
        }
        match &known.stage {
            FileStage::Failed(trouble) => return Look::Failed(*trouble),
            FileStage::Looking | FileStage::Reading(_) => {}
            FileStage::Found | FileStage::Saved | FileStage::Copied => {
                app::apply_later(Action::OnFile(file.clone(), FileAct::Show), cx);
            }
            FileStage::Shown(content) => {
                let (content, largest) = (content.clone(), self.largest);
                let drawn = cx
                    .background_executor()
                    .spawn(async move { decoded(content.bytes(), largest) });
                let file_drawn = file.clone();
                let task = cx.spawn(async move |view, cx| {
                    let drawn = drawn.await;
                    view.update(cx, |view, cx| {
                        view.pictures().keep(file_drawn, drawn, cx);
                        cx.notify();
                    })
                    .ok();
                });
                self.drawn.insert(file.clone(), Drawn::Drawing(task));
            }
        }
        Look::Loading(Some(known.clone()))
    }

    fn keep(&mut self, file: HostPath, drawn: Option<RenderImage>, cx: &mut App) {
        let drawn = match drawn {
            Some(picture) => Drawn::Done(Arc::new(picture)),
            None => Drawn::Broken,
        };
        self.drawn.insert(file.clone(), drawn);
        self.order.push(file);
        while self.order.len() > MOST_KEPT {
            let mut order = self.order.iter();
            let Some(place) = order.position(|file| !self.looked_at.contains(file)) else {
                return;
            };
            let oldest = self.order.remove(place);
            self.let_go(&oldest, cx);
        }
    }

    pub fn try_again<V: HasPictures + 'static>(file: &HostPath, cx: &mut Context<V>) {
        app::apply_later(Action::OnFile(file.clone(), FileAct::TryAgain), cx);
        let (view, file) = (cx.entity(), file.clone());
        cx.defer(move |cx| {
            view.update(cx, |view, cx| {
                let pictures = view.pictures();
                pictures.order.retain(|kept| *kept != file);
                pictures.let_go(&file, cx);
                cx.notify();
            });
        });
    }

    pub fn clear(&mut self, cx: &mut App) {
        self.order.clear();
        for file in self.drawn.keys().cloned().collect::<Vec<_>>() {
            self.let_go(&file, cx);
        }
    }

    fn let_go(&mut self, file: &HostPath, cx: &mut App) {
        if let Some(Drawn::Done(picture)) = self.drawn.remove(file) {
            cx.defer(move |cx| cx.drop_image(picture, None));
        }
    }
}

fn is_heif(bytes: &[u8]) -> bool {
    let brand = bytes
        .get(4..12)
        .and_then(|start| start.strip_prefix(b"ftyp"));
    brand.is_some_and(|brand| HEIF_BRANDS.iter().any(|known| *known == brand))
}

#[cfg(target_os = "macos")]
fn photo(bytes: &[u8], largest: (u32, u32)) -> Option<DynamicImage> {
    crate::system_pictures::drawn(bytes, largest, |width, height| {
        width.max(height) <= WIDEST && u64::from(width) * u64::from(height) * 4 <= MOST_MEMORY
    })
}

#[cfg(not(target_os = "macos"))]
fn photo(_: &[u8], _: (u32, u32)) -> Option<DynamicImage> {
    None
}

fn picture(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(WIDEST);
    limits.max_image_height = Some(WIDEST);
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    Some(picture)
}

pub fn decoded(bytes: &[u8], (width, height): (u32, u32)) -> Option<RenderImage> {
    let mut picture = match is_heif(bytes) {
        true => photo(bytes, (width, height))?,
        false => picture(bytes)?,
    };
    if picture.width() > width || picture.height() > height {
        picture = picture.thumbnail(width, height);
    }
    let mut pixels = picture.into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(RenderImage::new(vec![Frame::new(pixels)]))
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    const LANDSCAPE: &[u8] = include_bytes!("../tests/fixtures/landscape.heic");
    const PORTRAIT: &[u8] = include_bytes!("../tests/fixtures/portrait.heic");

    fn size_and_colors(photo: &[u8], largest: (u32, u32)) -> (i32, i32, Vec<char>) {
        let shown = decoded(photo, largest).expect("照片");
        let size = shown.size(0);
        let (width, height) = (size.width.0, size.height.0);
        let bytes = shown.as_bytes(0).expect("畫面");
        let corners = [
            (0, 0),
            (width - 1, 0),
            (0, height - 1),
            (width - 1, height - 1),
        ];
        let colors = corners.map(|(x, y)| {
            let at = usize::try_from((y * width + x) * 4).expect("位置");
            if bytes[at + 2] > bytes[at] { 'r' } else { 'b' }
        });
        (width, height, colors.to_vec())
    }

    #[test]
    fn photos_from_a_phone_stand_the_right_way_up() {
        assert_eq!(
            size_and_colors(LANDSCAPE, (1000, 1000)),
            (64, 32, vec!['r', 'r', 'b', 'b'])
        );
        assert_eq!(
            size_and_colors(PORTRAIT, (1000, 1000)),
            (32, 64, vec!['b', 'r', 'b', 'r'])
        );
    }

    #[test]
    fn photos_from_a_phone_are_made_smaller() {
        let (width, height, _) = size_and_colors(PORTRAIT, (16, 16));
        assert_eq!((width, height), (8, 16));
    }

    #[test]
    fn a_broken_photo_is_not_drawn() {
        assert!(decoded(&LANDSCAPE[..200], (1000, 1000)).is_none());
    }
}
