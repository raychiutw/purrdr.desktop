use std::path::Path;
use std::rc::Rc;

use gpui_kit::{App, Global};

pub trait SystemFiles {
    fn open(&self, file: &Path, cx: &mut App);
    fn quick_look(&self, file: &Path, cx: &mut App);
}

struct Files(Rc<dyn SystemFiles>);

impl Global for Files {}

pub fn use_system_files(files: Rc<dyn SystemFiles>, cx: &mut App) {
    cx.set_global(Files(files));
}

pub fn open(file: &Path, cx: &mut App) {
    match cx.try_global::<Files>().map(|files| files.0.clone()) {
        Some(files) => files.open(file, cx),
        None => cx.open_with_system(file),
    }
}

pub fn quick_look(file: &Path, cx: &mut App) {
    match cx.try_global::<Files>().map(|files| files.0.clone()) {
        Some(files) => files.quick_look(file, cx),
        None => quick_look_in_system(file, cx),
    }
}

#[cfg(target_os = "macos")]
fn quick_look_in_system(file: &Path, _: &mut App) {
    mac::quick_look(file);
}

#[cfg(not(target_os = "macos"))]
fn quick_look_in_system(file: &Path, cx: &mut App) {
    cx.open_with_system(file);
}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;
    use std::path::Path;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{AnyThread as _, DefinedClass as _, MainThreadMarker, define_class, msg_send};
    use objc2_foundation::{NSString, NSURL};

    #[link(name = "Quartz", kind = "framework")]
    unsafe extern "C" {}

    thread_local! {
        static SHOWN: RefCell<Option<Retained<Shown>>> = const { RefCell::new(None) };
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "PurrdrQuickLook"]
        #[ivars = Retained<NSURL>]
        struct Shown;

        impl Shown {
            #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
            fn count(&self, _: *mut AnyObject) -> isize {
                1
            }

            #[unsafe(method(previewPanel:previewItemAtIndex:))]
            fn item(&self, _: *mut AnyObject, _: isize) -> *const NSURL {
                Retained::as_ptr(self.ivars())
            }
        }
    );

    impl Shown {
        fn new(file: Retained<NSURL>) -> Retained<Self> {
            let this = Self::alloc().set_ivars(file);
            unsafe { msg_send![super(this), init] }
        }
    }

    pub fn quick_look(file: &Path) {
        if MainThreadMarker::new().is_none() {
            return;
        }
        let (Some(class), Some(path)) = (AnyClass::get(c"QLPreviewPanel"), file.to_str()) else {
            return;
        };
        let shown = Shown::new(NSURL::fileURLWithPath(&NSString::from_str(path)));
        unsafe {
            let panel: Option<Retained<AnyObject>> = msg_send![class, sharedPreviewPanel];
            let Some(panel) = panel else {
                return;
            };
            let () = msg_send![&*panel, setDataSource: &*shown];
            let () = msg_send![&*panel, reloadData];
            let () = msg_send![&*panel, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
        }
        SHOWN.with(|kept| kept.replace(Some(shown)));
    }
}
