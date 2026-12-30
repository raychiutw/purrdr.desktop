use purrdr_relay_client as relay;

use crate::services::{Event, Reach, Reporter};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThisComputer {
    #[default]
    NotLookedFor,
    NotInstalled,
    NotRunning,
    Ready,
}

impl From<relay::ThisComputer> for ThisComputer {
    fn from(found: relay::ThisComputer) -> Self {
        match found {
            relay::ThisComputer::NotInstalled => Self::NotInstalled,
            relay::ThisComputer::NotRunning => Self::NotRunning,
            relay::ThisComputer::Ready => Self::Ready,
        }
    }
}

impl Reach {
    pub async fn look_for_this_computer(self, reporter: Reporter) {
        let found = self.client.this_computer().await.into();
        reporter.report(Event::ThisComputer(found));
    }
}
