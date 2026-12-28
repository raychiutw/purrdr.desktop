use block2::{DynBlock, RcBlock};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread as _, DefinedClass as _, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use purrdr_desktop_core::{Notification, NotificationTag};

use super::{Clicks, Errand, went_wrong};

pub fn listen(clicks: Clicks) -> Option<impl FnMut(Errand) + Send + 'static> {
    NSBundle::mainBundle().bundleIdentifier()?;
    let listener = Listener::new(clicks);
    UNUserNotificationCenter::currentNotificationCenter()
        .setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    std::mem::forget(listener);
    Some(|errand| autoreleasepool(|_| run(errand)))
}

fn run(errand: Errand) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    match errand {
        Errand::AskPermission => {
            let answered = RcBlock::new(|_: Bool, error: *mut NSError| report(error));
            center.requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &answered,
            );
        }
        Errand::Show(notification) => show(&center, &notification),
        Errand::Withdraw(tag) => withdraw(&center, &tag),
    }
}

fn show(center: &UNUserNotificationCenter, notification: &Notification) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(notification.tag.as_str()),
        &content,
        None,
    );
    let sent = RcBlock::new(|error: *mut NSError| report(error));
    center.addNotificationRequest_withCompletionHandler(&request, Some(&sent));
}

fn withdraw(center: &UNUserNotificationCenter, tag: &NotificationTag) {
    let tags = NSArray::from_retained_slice(&[NSString::from_str(tag.as_str())]);
    center.removePendingNotificationRequestsWithIdentifiers(&tags);
    center.removeDeliveredNotificationsWithIdentifiers(&tags);
}

fn report(error: *mut NSError) {
    if let Some(error) = unsafe { error.as_ref() } {
        went_wrong(&error.localizedDescription());
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = Clicks]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl UNUserNotificationCenterDelegate for Listener {
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn clicked(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            done: &DynBlock<dyn Fn()>,
        ) {
            let tag = response.notification().request().identifier();
            self.ivars().click(&tag.to_string());
            done.call(());
        }

        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn arrives_in_front(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            present: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            present.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }
    }
);

impl Listener {
    fn new(clicks: Clicks) -> Retained<Self> {
        let listener = Self::alloc().set_ivars(clicks);
        unsafe { msg_send![super(listener), init] }
    }
}
