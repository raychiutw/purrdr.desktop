use std::ffi::c_void;
use std::ptr::{NonNull, null};

use image::{DynamicImage, RgbaImage};
use objc2::rc::autoreleasepool;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSData, NSDictionary, NSNumber, NSRect, NSString};

const RGBA_PREMULTIPLIED: u32 = 1 | 4 << 12;

#[link(name = "ImageIO", kind = "framework")]
unsafe extern "C" {
    static kCGImagePropertyPixelWidth: &'static NSString;
    static kCGImagePropertyPixelHeight: &'static NSString;
    static kCGImagePropertyOrientation: &'static NSString;
    static kCGImageSourceCreateThumbnailFromImageAlways: &'static NSString;
    static kCGImageSourceCreateThumbnailWithTransform: &'static NSString;
    static kCGImageSourceThumbnailMaxPixelSize: &'static NSString;

    fn CGImageSourceCreateWithData(data: &NSData, options: *const c_void) -> *const c_void;
    fn CGImageSourceGetPrimaryImageIndex(source: *const c_void) -> usize;
    fn CGImageSourceCopyPropertiesAtIndex(
        source: *const c_void,
        index: usize,
        options: *const c_void,
    ) -> *const c_void;
    fn CGImageSourceCreateThumbnailAtIndex(
        source: *const c_void,
        index: usize,
        options: &NSDictionary<NSString, NSNumber>,
    ) -> *const c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGColorSpaceSRGB: &'static NSString;

    fn CGColorSpaceCreateWithName(name: &NSString) -> *const c_void;
    fn CGImageGetWidth(picture: *const c_void) -> usize;
    fn CGImageGetHeight(picture: *const c_void) -> usize;
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits: usize,
        bytes_in_row: usize,
        colors: *const c_void,
        info: u32,
    ) -> *const c_void;
    fn CGContextDrawImage(context: *const c_void, place: NSRect, picture: *const c_void);
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

struct Owned(NonNull<c_void>);

impl Owned {
    fn new(object: *const c_void) -> Option<Self> {
        NonNull::new(object.cast_mut()).map(Self)
    }

    fn get(&self) -> *const c_void {
        self.0.as_ptr()
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.get()) }
    }
}

pub fn drawn(
    content: &[u8],
    largest: (u32, u32),
    is_allowed: impl Fn(u32, u32) -> bool,
) -> Option<DynamicImage> {
    autoreleasepool(|_| {
        let content = NSData::with_bytes(content);
        let source = Owned::new(unsafe { CGImageSourceCreateWithData(&content, null()) })?;
        let main = unsafe { CGImageSourceGetPrimaryImageIndex(source.get()) };
        let (width, height) = size(&source, main)?;
        if !is_allowed(width, height) {
            return None;
        }
        let picture = upright(&source, main, longest_side((width, height), largest))?;
        pixels(&picture).map(DynamicImage::ImageRgba8)
    })
}

fn size(source: &Owned, place: usize) -> Option<(u32, u32)> {
    let told = unsafe { CGImageSourceCopyPropertiesAtIndex(source.get(), place, null()) };
    let told = Owned::new(told)?;
    let told = unsafe { told.0.cast::<NSDictionary<NSString, AnyObject>>().as_ref() };
    let number = |key: &NSString| {
        let value = told.objectForKey(key)?;
        value.downcast_ref::<NSNumber>().map(NSNumber::as_u32)
    };
    let (width, height, orientation) = unsafe {
        (
            number(kCGImagePropertyPixelWidth)?,
            number(kCGImagePropertyPixelHeight)?,
            number(kCGImagePropertyOrientation).unwrap_or(1),
        )
    };
    let lies_down = (5..=8).contains(&orientation);
    let size = if lies_down {
        (height, width)
    } else {
        (width, height)
    };
    (width > 0 && height > 0).then_some(size)
}

fn longest_side((width, height): (u32, u32), largest: (u32, u32)) -> u32 {
    let share = |most: u32, side: u32| f64::from(most) / f64::from(side);
    let share = share(largest.0, width).min(share(largest.1, height));
    let longest = f64::from(width.max(height)) * share.min(1.);
    longest.ceil().max(1.) as u32
}

fn upright(source: &Owned, place: usize, longest: u32) -> Option<Owned> {
    let yes = NSNumber::new_bool(true);
    let longest = NSNumber::new_u32(longest);
    let picture = unsafe {
        let options = NSDictionary::from_slices(
            &[
                kCGImageSourceCreateThumbnailFromImageAlways,
                kCGImageSourceCreateThumbnailWithTransform,
                kCGImageSourceThumbnailMaxPixelSize,
            ],
            &[&*yes, &*yes, &*longest],
        );
        CGImageSourceCreateThumbnailAtIndex(source.get(), place, &options)
    };
    Owned::new(picture)
}

fn pixels(picture: &Owned) -> Option<RgbaImage> {
    let (width, height) = unsafe {
        (
            CGImageGetWidth(picture.get()),
            CGImageGetHeight(picture.get()),
        )
    };
    let mut drawn = RgbaImage::new(width.try_into().ok()?, height.try_into().ok()?);
    let place = NSRect::new(
        Default::default(),
        objc2_foundation::NSSize::new(width as f64, height as f64),
    );
    unsafe {
        let colors = Owned::new(CGColorSpaceCreateWithName(kCGColorSpaceSRGB))?;
        let context = Owned::new(CGBitmapContextCreate(
            drawn.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            colors.get(),
            RGBA_PREMULTIPLIED,
        ))?;
        CGContextDrawImage(context.get(), place, picture.get());
    }
    for pixel in drawn.pixels_mut() {
        let [.., opacity] = pixel.0;
        if (1..u8::MAX).contains(&opacity) {
            for part in &mut pixel.0[..3] {
                let whole = u32::from(*part) * 255 / u32::from(opacity);
                *part = whole.min(255) as u8;
            }
        }
    }
    Some(drawn)
}
