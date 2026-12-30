use jiff::{Timestamp, ZonedDateTime};
use purrdr_relay_client::{ModelGroup, UsagePeriod};
use serde::{Deserialize, Serialize};

use crate::{Language, Text, UsageAgent, told_reset};

pub(crate) const THRESHOLDS: [u8; 2] = [80, 95];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ToldUsage {
    limit: String,
    threshold: u8,
    resets_at: Timestamp,
}

pub(crate) struct UsageNews {
    pub agent: UsageAgent,
    pub period: UsagePeriod,
    pub models: Option<ModelGroup>,
    pub threshold: u8,
    pub resets_at: Timestamp,
}

impl UsageNews {
    pub fn limit(&self) -> String {
        let agent = self.agent.name();
        format!("{agent}:{:?}:{:?}", self.models, self.period)
    }

    pub fn is_first_told(&self, told: &mut Vec<ToldUsage>, now: Timestamp) -> bool {
        told.retain(|told| told.resets_at > now);
        let news = ToldUsage {
            limit: self.limit(),
            threshold: self.threshold,
            resets_at: self.resets_at,
        };
        let is_new = !told.contains(&news);
        if is_new {
            told.push(news);
        }
        is_new
    }

    pub fn title(&self, language: Language) -> String {
        Text::PlanUsageIsAt
            .in_language(language)
            .replace("{name}", self.agent.name())
            .replace("{percent}", &self.threshold.to_string())
    }

    pub fn body(&self, now: &ZonedDateTime, language: Language) -> String {
        let period = match self.period {
            UsagePeriod::FiveHours => Text::FiveHourUsage,
            UsagePeriod::Week => Text::SevenDayUsage,
            _ => Text::OneMonthUsage,
        };
        let resets_on = self
            .resets_at
            .to_zoned_datetime(now.time_zone().clone())
            .date();
        let told = match resets_on <= now.date() {
            true => Text::ResetsTodayAt,
            false => Text::ResetsLater,
        };
        let told = told
            .in_language(language)
            .replace("{usage}", period.in_language(language))
            .replace("{when}", &told_reset(self.resets_at, now, language));
        let models = self.models.map(|models| match models {
            ModelGroup::Gemini => Text::GeminiModels,
            _ => Text::OtherModels,
        });
        match models {
            Some(models) => format!("{}\n{told}", models.in_language(language)),
            None => told,
        }
    }
}
