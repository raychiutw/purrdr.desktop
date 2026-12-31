use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::sleep;
use std::time::Duration;

use purrdr_desktop_core::{SecretStore, SecretStoreFailed};

#[derive(Default)]
pub struct MemorySecrets {
    kept: Mutex<HashMap<String, Vec<u8>>>,
    stuck: Mutex<HashSet<String>>,
    locked: Mutex<HashSet<String>>,
    busy: Mutex<HashSet<String>>,
    times_loaded: AtomicUsize,
    times_loaded_quietly: AtomicUsize,
    pub cannot_save: AtomicBool,
    pub cannot_load: AtomicBool,
    pub cannot_load_quietly: AtomicBool,
    pub cannot_delete: AtomicBool,
    pub is_slow_to_delete: AtomicBool,
}

impl MemorySecrets {
    pub fn count(&self) -> usize {
        self.kept.lock().expect("祕密").len()
    }

    pub fn names(&self) -> Vec<String> {
        let kept = self.kept.lock().expect("祕密");
        let mut names: Vec<_> = kept.keys().cloned().collect();
        names.sort();
        names
    }

    pub fn put(&self, name: &str, secret: impl Into<Vec<u8>>) {
        let mut kept = self.kept.lock().expect("祕密");
        kept.insert(name.into(), secret.into());
    }

    pub fn keep(&self, name: &str, is_stuck: bool) {
        let mut stuck = self.stuck.lock().expect("祕密");
        if is_stuck {
            stuck.insert(name.into());
        } else {
            stuck.remove(name);
        }
    }

    pub fn lock(&self, name: &str) {
        self.locked.lock().expect("祕密").insert(name.into());
    }

    pub fn is_busy_once(&self, name: &str) {
        self.busy.lock().expect("祕密").insert(name.into());
    }

    pub fn unlock(&self, name: &str) {
        self.locked.lock().expect("祕密").remove(name);
    }

    pub fn times_loaded(&self) -> usize {
        self.times_loaded.load(Ordering::SeqCst)
    }

    pub fn times_loaded_quietly(&self) -> usize {
        self.times_loaded_quietly.load(Ordering::SeqCst)
    }

    fn read(&self, name: &str, times: &AtomicUsize) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        times.fetch_add(1, Ordering::SeqCst);
        let is_locked = self.locked.lock().expect("祕密").contains(name);
        let is_busy = self.busy.lock().expect("祕密").remove(name);
        if is_locked || is_busy || works(&self.cannot_load).is_err() {
            return Err(SecretStoreFailed);
        }
        Ok(self.kept.lock().expect("祕密").get(name).cloned())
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
        self.read(name, &self.times_loaded)
    }

    fn load_quietly(&self, name: &str) -> Result<Option<Vec<u8>>, SecretStoreFailed> {
        let secret = self.read(name, &self.times_loaded_quietly);
        works(&self.cannot_load_quietly).and(secret)
    }

    fn delete(&self, name: &str) -> Result<(), SecretStoreFailed> {
        works(&self.cannot_delete)?;
        if self.is_slow_to_delete.load(Ordering::SeqCst) {
            sleep(Duration::from_millis(200));
        }
        if self.stuck.lock().expect("祕密").contains(name) {
            return Err(SecretStoreFailed);
        }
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
