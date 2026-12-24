use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use purrdr_desktop_core::{SecretStore, SecretStoreFailed};

#[derive(Default)]
pub struct MemorySecrets {
    kept: Mutex<HashMap<String, Vec<u8>>>,
    pub cannot_save: AtomicBool,
    pub cannot_load: AtomicBool,
    pub cannot_delete: AtomicBool,
}

impl MemorySecrets {
    pub fn count(&self) -> usize {
        self.kept.lock().expect("祕密").len()
    }

    pub fn forget_all(&self) {
        self.kept.lock().expect("祕密").clear();
    }
}

impl SecretStore for MemorySecrets {
    fn save(&self, name: &str, secret: &[u8]) -> Result<(), SecretStoreFailed> {
        works(&self.cannot_save)?;
        self.kept
            .lock()
            .expect("祕密")
            .insert(name.into(), secret.into());
        Ok(())
    }

    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        works(&self.cannot_load)?;
        Ok(self.kept.lock().expect("祕密").get(name).cloned())
    }

    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed> {
        works(&self.cannot_delete)?;
        self.kept.lock().expect("祕密").remove(name);
        Ok(())
    }
}

fn works(broken: &AtomicBool) -> Result<(), SecretStoreFailed> {
    if broken.load(Ordering::SeqCst) {
        Err(SecretStoreFailed)
    } else {
        Ok(())
    }
}
