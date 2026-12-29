use std::cell::Cell;
use std::ptr::NonNull;

use block2::{DynBlock, RcBlock};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread as _, DefinedClass as _, define_class, msg_send};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSBundle, NSError, NSString, NSURL};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSetting, UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use purrdr_desktop_core::{Notification, NotificationPermission, NotificationTag};

use super::{Clicks, Errand, Permissions, Sounds, Withdrawn, went_wrong};

const SETTINGS: &str = "x-apple.systempreferences:com.apple.Notifications-Settings.extension";

pub fn listen(
    clicks: Clicks,
    permissions: Permissions,
    _: Sounds,
) -> Option<impl FnMut(Errand) + Send + 'static> {
    NSBundle::mainBundle().bundleIdentifier()?;
    let listener = Listener::new(clicks);
    UNUserNotificationCenter::currentNotificationCenter()
        .setDelegate(Some(ProtocolObject::from_ref(&*listener)));
    std::mem::forget(listener);
    Some(move |errand| autoreleasepool(|_| run(errand, &permissions)))
}

pub fn has_settings() -> bool {
    true
}

pub fn open_settings() {
    let id = NSBundle::mainBundle().bundleIdentifier();
    let page = id.map_or(SETTINGS.to_owned(), |id| format!("{SETTINGS}?id={id}"));
    if let Some(page) = NSURL::URLWithString(&NSString::from_str(&page)) {
        NSWorkspace::sharedWorkspace().openURL(&page);
    }
}

fn run(errand: Errand, permissions: &Permissions) {
    let center = UNUserNotificationCenter::currentNotificationCenter();
    match errand {
        Errand::AskPermission => ask(permissions),
        Errand::LookUpPermission => look_up(permissions, MissingBadges::Ask),
        Errand::LookUpSound => {}
        Errand::Show(notification) => show(&center, &notification),
        Errand::Withdraw(tag) => withdraw(&center, &tag),
        Errand::WithdrawAll(withdrawn) => withdraw_all(&center, withdrawn),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MissingBadges {
    Ask,
    Leave,
}

fn ask(permissions: &Permissions) {
    let permissions = permissions.clone();
    let answered = RcBlock::new(move |_: Bool, error: *mut NSError| {
        report(error);
        look_up(&permissions, MissingBadges::Leave);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert
                | UNAuthorizationOptions::Sound
                | UNAuthorizationOptions::Badge,
            &answered,
        );
}

fn look_up(permissions: &Permissions, missing_badges: MissingBadges) {
    let permissions = permissions.clone();
    let found = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        let settings = unsafe { settings.as_ref() };
        let status = settings.authorizationStatus();
        let badges = settings.badgeSetting();
        let was_asked = status != UNAuthorizationStatus::NotDetermined;
        let is_allowed = was_asked && status != UNAuthorizationStatus::Denied;
        let were_never_asked = is_allowed && badges == UNNotificationSetting::NotSupported;
        if were_never_asked && missing_badges == MissingBadges::Ask {
            return ask(&permissions);
        }
        permissions
            .tell_dock_number_is_blocked(was_asked && badges != UNNotificationSetting::Enabled);
        permissions.tell(if status == UNAuthorizationStatus::Denied {
            NotificationPermission::Blocked
        } else {
            NotificationPermission::NotBlocked
        });
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getNotificationSettingsWithCompletionHandler(&found);
}

fn show(center: &UNUserNotificationCenter, notification: &Notification) {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&notification.title));
    content.setBody(&NSString::from_str(&notification.body));
    if notification.has_sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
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

fn withdraw_all(center: &UNUserNotificationCenter, withdrawn: Withdrawn) {
    center.removeAllPendingNotificationRequests();
    center.removeAllDeliveredNotifications();
    let withdrawn = Cell::new(Some(withdrawn));
    let answered = RcBlock::new(move |_: NonNull<NSArray<UNNotification>>| {
        drop(withdrawn.take());
    });
    center.getDeliveredNotificationsWithCompletionHandler(&answered);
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
