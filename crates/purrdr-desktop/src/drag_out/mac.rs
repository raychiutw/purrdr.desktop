use std::cell::RefCell;
use std::path::{Path, PathBuf};

use async_channel::Sender;
use block2::{DynBlock, RcBlock};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Div, Stateful, Window, div};
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send,
};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSFilePromiseProvider, NSFilePromiseProviderDelegate, NSImage,
    NSPasteboardWriting,
};
use objc2_foundation::{
    NSArray, NSError, NSOperationQueue, NSPoint, NSRect, NSSize, NSString, NSURL, ns_string,
};
use purrdr_desktop_core::{Action, FileItem, FilesAct, FilesWindow, HostId, TransferStatus};

use crate::system_panels::view_of;
use crate::{app, layout, theme};

const ICON: f64 = 32.;
const STAGGER: f64 = 6.;

#[derive(Clone)]
struct Dragged {
    host: HostId,
    items: Vec<(String, String, bool)>,
}

struct Picture(String);

impl Render for Picture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(layout::WIDE_GAP)
            .py(layout::TAG_GAP)
            .rounded(layout::CONTROL_RADIUS)
            .bg(theme::color(purrdr_desktop_core::Token::SurfaceRaised, cx))
            .text_size(layout::BODY_TEXT)
            .child(self.0.clone())
    }
}

pub fn from_row(row: Stateful<Div>, item: &FileItem, shown: &FilesWindow) -> Stateful<Div> {
    let selected = shown.selected_items();
    let is_selected = selected.iter().any(|kept| kept.path == item.path);
    let items = if is_selected { selected } else { vec![item] };
    let items = items.into_iter();
    let items = items.map(|item| (item.path.clone(), item.name.clone(), item.is_folder));
    let dragged = Dragged {
        host: shown.host.clone(),
        items: items.collect(),
    };
    let name = item.name.clone();
    row.on_drag(dragged, move |_, _, _, cx| {
        cx.new(|_| Picture(name.clone()))
    })
    .external_drag_payload(|dragged: &Dragged, window, cx| {
        if begin(dragged, window, cx).is_some() {
            cx.stop_active_drag(window);
        }
        None
    })
}

struct Wanted {
    path: String,
    to: PathBuf,
    finished: RcBlock<dyn Fn(*mut NSError)>,
}

struct Promise {
    path: String,
    name: String,
    wants: Sender<Wanted>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PurrdrFilePromise"]
    #[ivars = Promise]
    struct PromisedFile;

    unsafe impl NSObjectProtocol for PromisedFile {}

    unsafe impl NSFilePromiseProviderDelegate for PromisedFile {
        #[unsafe(method_id(filePromiseProvider:fileNameForType:))]
        fn file_name(&self, _: &NSFilePromiseProvider, _: &NSString) -> Retained<NSString> {
            NSString::from_str(&self.ivars().name)
        }

        #[unsafe(method(filePromiseProvider:writePromiseToURL:completionHandler:))]
        fn write(
            &self,
            _: &NSFilePromiseProvider,
            to: &NSURL,
            finished: &DynBlock<dyn Fn(*mut NSError)>,
        ) {
            let kept = self.ivars();
            let to = to.path().map(|path| PathBuf::from(path.to_string()));
            let wanted = to.map(|to| Wanted {
                path: kept.path.clone(),
                to,
                finished: finished.copy(),
            });
            let is_asked = wanted.is_some_and(|wanted| kept.wants.try_send(wanted).is_ok());
            if !is_asked {
                finished.call((Retained::as_ptr(&not_written()).cast_mut(),));
            }
        }

        #[unsafe(method_id(operationQueueForFilePromiseProvider:))]
        fn queue(&self, _: &NSFilePromiseProvider) -> Retained<NSOperationQueue> {
            NSOperationQueue::mainQueue()
        }
    }
);

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PurrdrFileDragSource"]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    unsafe impl NSDraggingSource for Source {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn allowed(&self, _: &NSDraggingSession, context: NSDraggingContext) -> NSDragOperation {
            if context == NSDraggingContext::OutsideApplication {
                NSDragOperation::Copy
            } else {
                NSDragOperation::None
            }
        }
    }
);

type Kept = (Vec<Retained<PromisedFile>>, Retained<Source>);

thread_local! {
    static DRAGGED: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

fn not_written() -> Retained<NSError> {
    NSError::new(512, ns_string!("NSCocoaErrorDomain"))
}

fn begin(dragged: &Dragged, window: &Window, cx: &mut App) -> Option<()> {
    let main_thread = MainThreadMarker::new()?;
    let view = view_of(window)?;
    let event = NSApplication::sharedApplication(main_thread).currentEvent()?;
    let at = view.convertPoint_fromView(event.locationInWindow(), None);
    let (wants, wanted) = async_channel::unbounded();
    let promises = dragged.items.iter().map(|(path, name, _)| {
        let promise = PromisedFile::alloc().set_ivars(Promise {
            path: path.clone(),
            name: name.clone(),
            wants: wants.clone(),
        });
        unsafe { msg_send![super(promise), init] }
    });
    let promises: Vec<Retained<PromisedFile>> = promises.collect();
    let items = promises.iter().zip(&dragged.items).enumerate();
    let items = items.map(|(place, (promise, (_, _, is_folder)))| {
        let (kind, picture) = if *is_folder {
            (ns_string!("public.folder"), ns_string!("NSFolder"))
        } else {
            (ns_string!("public.data"), ns_string!("NSMultipleDocuments"))
        };
        let provider = NSFilePromiseProvider::initWithFileType_delegate(
            NSFilePromiseProvider::alloc(),
            kind,
            ProtocolObject::from_ref(&**promise),
        );
        let writer: &ProtocolObject<dyn NSPasteboardWriting> = ProtocolObject::from_ref(&*provider);
        let item = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), writer);
        let shift = STAGGER * f64::from(u8::try_from(place.min(4)).unwrap_or(4));
        let frame = NSRect::new(
            NSPoint::new(at.x + shift - ICON / 2., at.y + shift - ICON / 2.),
            NSSize::new(ICON, ICON),
        );
        let image = NSImage::imageNamed(picture);
        unsafe { item.setDraggingFrame_contents(frame, image.as_deref().map(|image| &**image)) };
        item
    });
    let items: Vec<_> = items.collect();
    let source: Retained<Source> =
        unsafe { msg_send![super(Source::alloc(main_thread).set_ivars(())), init] };
    view.beginDraggingSessionWithItems_event_source(
        &NSArray::from_retained_slice(&items),
        &event,
        ProtocolObject::from_ref(&*source),
    );
    DRAGGED.with(|kept| kept.replace(Some((promises, source))));
    let host = dragged.host.clone();
    cx.spawn(async move |cx| {
        while let Ok(wanted) = wanted.recv().await {
            cx.update(|cx| save(&host, wanted, cx));
        }
    })
    .detach();
    Some(())
}

fn save(host: &HostId, wanted: Wanted, cx: &mut App) {
    let Wanted { path, to, finished } = wanted;
    let into = to.parent().unwrap_or(Path::new("/")).to_owned();
    let known = |cx: &App| {
        let state = app::desktop(cx).read(cx).state();
        let window = state.files_window(host);
        let transfers = window.map(|window| window.transfers.iter());
        let ids = transfers.into_iter().flatten().map(|kept| kept.id);
        ids.collect::<Vec<_>>()
    };
    let before = known(cx);
    let download = FilesAct::Download {
        paths: vec![path],
        into,
    };
    app::apply(Action::OnFiles(host.clone(), download), cx);
    let started = known(cx).into_iter().find(|id| !before.contains(id));
    let fail = |finished: &RcBlock<dyn Fn(*mut NSError)>| {
        finished.call((Retained::as_ptr(&not_written()).cast_mut(),));
    };
    let Some(id) = started else {
        return fail(&finished);
    };
    let host = host.clone();
    let mut finished = Some(finished);
    let watched = std::rc::Rc::new(RefCell::new(None::<gpui_kit::Subscription>));
    let watching = watched.clone();
    let desktop = app::desktop(cx);
    let subscription = cx.observe(&desktop, move |desktop, cx| {
        let state = desktop.read(cx).state();
        let window = state.files_window(&host);
        let mut transfers = window
            .map(|window| window.transfers.iter())
            .into_iter()
            .flatten();
        let status = transfers
            .find(|kept| kept.id == id)
            .map(|kept| &kept.status);
        let is_done = match status {
            Some(TransferStatus::Done { .. }) => true,
            Some(TransferStatus::Failed(_)) | None => false,
            Some(_) => return,
        };
        if let Some(finished) = finished.take() {
            if is_done {
                finished.call((std::ptr::null_mut(),));
            } else {
                fail(&finished);
            }
        }
        watching.borrow_mut().take();
    });
    watched.replace(Some(subscription));
}
