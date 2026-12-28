use objc2::rc::autoreleasepool;
use objc2_foundation::{
    NSAppleEventManager, NSArray, NSBundle, NSNumber, NSURLVolumeIsReadOnlyKey,
};
use purrdr_desktop_core::LoginItemStatus;
use smappservice_rs::{AppService, ServiceStatus, ServiceType};

use super::went_wrong;

const REASON: u32 = u32::from_be_bytes(*b"prdt");
const OPENED_AT_LOGIN: u32 = u32::from_be_bytes(*b"lgit");

pub fn opened_at_login() -> bool {
    let event = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent();
    let reason = event.and_then(|event| event.paramDescriptorForKeyword(REASON));
    reason.is_some_and(|reason| reason.enumCodeValue() == OPENED_AT_LOGIN)
}

pub struct Item {
    may_go_away: bool,
}

impl Item {
    pub fn new() -> Self {
        Self {
            may_go_away: is_read_only(),
        }
    }

    pub fn status(&self) -> LoginItemStatus {
        if self.may_go_away {
            return LoginItemStatus::MustMove;
        }
        autoreleasepool(|_| match service().status() {
            ServiceStatus::Enabled => LoginItemStatus::On,
            ServiceStatus::RequiresApproval => LoginItemStatus::NeedsApproval,
            ServiceStatus::NotRegistered | ServiceStatus::NotFound => LoginItemStatus::Off,
        })
    }

    pub fn turn(&self, on: bool) {
        if self.may_go_away {
            return;
        }
        let turned = autoreleasepool(|_| match on {
            true => service().register(),
            false => service().unregister(),
        });
        if let Err(error) = turned {
            went_wrong(&error);
        }
    }
}

fn service() -> AppService {
    AppService::new(ServiceType::MainApp)
}

fn is_read_only() -> bool {
    let key = unsafe { NSURLVolumeIsReadOnlyKey };
    let place = NSBundle::mainBundle().bundleURL();
    let found = place.resourceValuesForKeys_error(&NSArray::from_slice(&[key]));
    let value = found.ok().and_then(|found| found.objectForKey(key));
    value.is_some_and(|value| {
        value
            .downcast::<NSNumber>()
            .is_ok_and(|value| value.as_bool())
    })
}
