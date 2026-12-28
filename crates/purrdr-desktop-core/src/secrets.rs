#[cfg(target_os = "linux")]
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(target_os = "macos")]
use std::sync::{Mutex, PoisonError, RwLock};

use keyring_core::{CredentialStore, Entry, Error};
#[cfg(target_os = "linux")]
use secret_service::{EncryptionType, blocking::SecretService};
#[cfg(target_os = "macos")]
use security_framework::os::macos::keychain::SecKeychain;

const SERVICE: &str = "purrdr-desktop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretStoreFailed;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asking {
    IfNeeded,
    Never,
}

pub trait SecretStore: Send + Sync {
    fn save(&self, name: &str, secret: &[u8]) -> Result<(), SecretStoreFailed>;
    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed>;
    fn load_quietly(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed>;
    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed>;
}

pub(crate) struct SystemSecretStore;

impl SecretStore for SystemSecretStore {
    fn save(&self, name: &str, secret: &[u8]) -> Result<(), SecretStoreFailed> {
        let _turn = turn_to_ask();
        entry(name)?
            .set_secret(secret)
            .map_err(|_| SecretStoreFailed)
    }

    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        let _turn = turn_to_ask();
        read(name)
    }

    fn load_quietly(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        quietly(name, || read(name))
    }

    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed> {
        let _turn = turn_to_ask();
        match entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(_) => Err(SecretStoreFailed),
        }
    }
}

fn read(name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
    match entry(name)?.get_secret() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(_) => Err(SecretStoreFailed),
    }
}

#[cfg(target_os = "macos")]
static MAY_ASK: RwLock<()> = RwLock::new(());

#[cfg(target_os = "macos")]
fn turn_to_ask() -> impl Drop {
    MAY_ASK.read().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(target_os = "macos")]
fn quietly<T>(
    _: &str,
    work: impl FnOnce() -> Result<T, SecretStoreFailed>,
) -> Result<T, SecretStoreFailed> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    let _nobody_is_asked = MAY_ASK.try_write().map_err(|_| SecretStoreFailed)?;
    let _silence = SecKeychain::disable_user_interaction().map_err(|_| SecretStoreFailed)?;
    work()
}

#[cfg(target_os = "linux")]
fn turn_to_ask() {}

#[cfg(target_os = "linux")]
fn quietly<T>(
    name: &str,
    work: impl FnOnce() -> Result<T, SecretStoreFailed>,
) -> Result<T, SecretStoreFailed> {
    let wanted = HashMap::from([("service", SERVICE), ("username", name)]);
    let service = SecretService::connect(EncryptionType::Plain).map_err(|_| SecretStoreFailed)?;
    let found = service.search_items(wanted);
    let found = found.map_err(|_| SecretStoreFailed)?;
    if !found.locked.is_empty() {
        return Err(SecretStoreFailed);
    }
    work()
}

#[cfg(target_os = "windows")]
fn turn_to_ask() {}

#[cfg(target_os = "windows")]
fn quietly<T>(
    _: &str,
    work: impl FnOnce() -> Result<T, SecretStoreFailed>,
) -> Result<T, SecretStoreFailed> {
    work()
}

#[cfg(target_os = "macos")]
fn entry(name: &str) -> Result<Entry, SecretStoreFailed> {
    open(
        || Ok(apple_native_keyring_store::keychain::Store::new()?),
        |store| Entry::new_in_store(store, SERVICE, name),
    )
}

#[cfg(target_os = "windows")]
fn entry(name: &str) -> Result<Entry, SecretStoreFailed> {
    let only_this_computer = std::collections::HashMap::from([("persistence", "Local")]);
    open(
        || Ok(windows_native_keyring_store::Store::new()?),
        |store| Entry::new_in_store_with_modifiers(store, SERVICE, name, &only_this_computer),
    )
}

#[cfg(target_os = "linux")]
fn entry(name: &str) -> Result<Entry, SecretStoreFailed> {
    open(
        || Ok(zbus_secret_service_keyring_store::Store::new()?),
        |store| Entry::new_in_store(store, SERVICE, name),
    )
}

fn open(
    store: impl FnOnce() -> Result<Arc<CredentialStore>, Error>,
    entry: impl FnOnce(&Arc<CredentialStore>) -> Result<Entry, Error>,
) -> Result<Entry, SecretStoreFailed> {
    store()
        .and_then(|store| entry(&store))
        .map_err(|_| SecretStoreFailed)
}
