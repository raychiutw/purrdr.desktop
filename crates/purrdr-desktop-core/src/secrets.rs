use std::sync::Arc;

use keyring_core::{CredentialStore, Entry, Error};

const SERVICE: &str = "purrdr-desktop";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecretStoreFailed;

pub trait SecretStore: Send + Sync {
    fn save(&self, name: &str, secret: &[u8]) -> Result<(), SecretStoreFailed>;
    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed>;
    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed>;
}

pub(crate) struct SystemSecretStore;

impl SecretStore for SystemSecretStore {
    fn save(&self, name: &str, secret: &[u8]) -> Result<(), SecretStoreFailed> {
        entry(name)?
            .set_secret(secret)
            .map_err(|_| SecretStoreFailed)
    }

    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        match entry(name)?.get_secret() {
            Ok(secret) => Ok(Some(secret)),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(SecretStoreFailed),
        }
    }

    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(_) => Err(SecretStoreFailed),
        }
    }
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
