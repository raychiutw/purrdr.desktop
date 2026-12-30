use std::cmp::Reverse;

use jiff::Timestamp;
use purrdr_relay_client::{Connection, Error, LastConnected, PairedDevice};

use crate::upkeep::{Reading, UpkeepTrouble};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClearedDevices {
    pub cleared: Vec<PairedDevice>,
    pub not_cleared: Vec<(PairedDevice, UpkeepTrouble)>,
    pub unsure: Vec<PairedDevice>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DevicesUpkeep {
    pub now: Reading<Vec<PairedDevice>>,
    pub picked: Option<Vec<PairedDevice>>,
    pub outcome: Option<ClearedDevices>,
    clearing: Vec<PairedDevice>,
    gone: Vec<PairedDevice>,
}

pub(crate) type Cleared = Vec<(PairedDevice, Result<(), UpkeepTrouble>)>;

pub(crate) async fn read(connection: &Connection) -> Result<Vec<PairedDevice>, Error> {
    let mut devices = connection.paired_devices().await?;
    devices.sort_by_key(|device| {
        let last = match &device.last_connected {
            LastConnected::At(at) => at.parse::<Timestamp>().ok(),
            _ => None,
        };
        let order = (!device.is_this_device, !is_connected(device));
        (order, Reverse(last))
    });
    Ok(devices)
}

pub(crate) async fn clear(connection: &Connection, devices: Vec<PairedDevice>) -> Cleared {
    let mut cleared = Vec::new();
    let mut is_cut_off = false;
    for device in devices {
        let result = match is_cut_off {
            true => Err(UpkeepTrouble::Offline),
            false => connection.remove_device(&device).await.map_err(Into::into),
        };
        is_cut_off |= matches!(result, Err(UpkeepTrouble::Offline | UpkeepTrouble::Unsure));
        cleared.push((device, result));
    }
    cleared
}

pub fn is_connected(device: &PairedDevice) -> bool {
    let ways = device.connected_by.as_deref();
    ways.is_some_and(|ways| !ways.is_empty())
}

fn is_same(one: &PairedDevice, other: &PairedDevice) -> bool {
    one.paired_at == other.paired_at && one.name == other.name
}

fn find(devices: &[PairedDevice], wanted: &PairedDevice) -> Option<PairedDevice> {
    let mut same = devices.iter().filter(|device| is_same(device, wanted));
    let found = same.next().cloned();
    found.filter(|_| same.next().is_none())
}

fn is_listed(devices: &[PairedDevice], wanted: &PairedDevice) -> bool {
    devices.iter().any(|device| is_same(device, wanted))
}

impl ClearedDevices {
    pub fn asked(&self) -> usize {
        self.cleared.len() + self.not_cleared.len() + self.unsure.len()
    }

    pub fn is_about_one(&self) -> bool {
        self.asked() == 1
    }

    fn settle(&mut self, listed: &[PairedDevice]) {
        for device in std::mem::take(&mut self.unsure) {
            if is_listed(listed, &device) {
                self.not_cleared.push((device, UpkeepTrouble::Offline));
            } else {
                self.cleared.push(device);
            }
        }
        for (device, _) in &mut self.not_cleared {
            if let Some(now) = find(listed, device) {
                *device = now;
            }
        }
        self.not_cleared
            .retain(|(device, _)| is_listed(listed, device));
    }
}

impl DevicesUpkeep {
    pub fn others(&self) -> impl Iterator<Item = &PairedDevice> {
        let known = self.now.known.iter().flatten();
        known.filter(|device| !device.is_this_device)
    }

    pub fn tells_last_connected(&self) -> bool {
        let mut known = self.now.known.iter().flatten();
        known.all(|device| device.last_connected != LastConnected::Unknown)
    }

    pub fn may_pick_several(&self) -> bool {
        self.others().count() > 1
    }

    pub fn is_clearing(&self) -> bool {
        !self.clearing.is_empty()
    }

    pub fn is_being_cleared(&self, device: &PairedDevice) -> bool {
        is_listed(&self.clearing, device)
    }

    pub fn is_picked(&self, device: &PairedDevice) -> bool {
        let picked = self.picked.as_ref();
        picked.is_some_and(|picked| is_listed(picked, device))
    }

    pub(crate) fn pick(&mut self, picks: bool) {
        if !self.is_clearing() {
            self.picked = picks.then(Vec::new);
            self.outcome = None;
        }
    }

    pub(crate) fn pick_one(&mut self, device: &PairedDevice, is_picked: bool) {
        let device = self.others().find(|known| *known == device).cloned();
        if let Some(device) = device
            && !self.is_clearing()
            && let Some(picked) = &mut self.picked
        {
            picked.retain(|kept| !is_same(kept, &device));
            if is_picked {
                picked.push(device);
            }
        }
    }

    pub(crate) fn clear(&mut self, wanted: &[PairedDevice]) -> Vec<PairedDevice> {
        if self.is_clearing() {
            return Vec::new();
        }
        let others: Vec<_> = self.others().cloned().collect();
        let wanted = wanted.iter().filter(|device| !device.is_this_device);
        for device in wanted {
            let known = others.iter().find(|known| *known == device).cloned();
            match known.or_else(|| find(&others, device)) {
                Some(known) => self.clearing.push(known),
                None if is_listed(&others, device) => {}
                None => self.gone.push(device.clone()),
            }
        }
        if self.is_clearing() {
            self.outcome = None;
        } else if !self.gone.is_empty() {
            self.cleared(Vec::new());
        }
        self.clearing.clone()
    }

    pub(crate) fn cleared(&mut self, results: Cleared) {
        self.clearing.clear();
        let mut outcome = ClearedDevices {
            cleared: std::mem::take(&mut self.gone),
            ..ClearedDevices::default()
        };
        for (device, result) in results {
            match result {
                Ok(()) => outcome.cleared.push(device),
                Err(UpkeepTrouble::Unsure) => outcome.unsure.push(device),
                Err(trouble) => outcome.not_cleared.push((device, trouble)),
            }
        }
        if let Some(known) = &mut self.now.known {
            known.retain(|device| !is_listed(&outcome.cleared, device));
        }
        if self.picked.is_some() {
            let kept = outcome.not_cleared.iter().map(|(device, _)| device);
            let kept: Vec<_> = kept.chain(&outcome.unsure).cloned().collect();
            self.picked = Some(kept).filter(|kept| !kept.is_empty());
        }
        self.outcome = Some(outcome);
        self.now.ask();
    }

    pub(crate) fn read(&mut self, read: Result<Vec<PairedDevice>, UpkeepTrouble>) {
        if !self.now.finish(read) {
            return;
        }
        let listed = self.now.known.as_deref().unwrap_or_default();
        if let Some(outcome) = &mut self.outcome {
            outcome.settle(listed);
        }
        self.outcome.take_if(|outcome| outcome.asked() == 0);
        if let Some(picked) = &mut self.picked {
            *picked = picked
                .iter()
                .filter_map(|kept| find(listed, kept))
                .collect();
        }
        let is_told = self.outcome.is_some();
        self.picked.take_if(|picked| is_told && picked.is_empty());
    }

    pub(crate) fn leave(&mut self) {
        self.picked = None;
        self.outcome.take_if(|outcome| outcome.unsure.is_empty());
    }
}
