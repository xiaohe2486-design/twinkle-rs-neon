//! Time-of-day and NOAA sunrise/sunset brightness rule evaluator.

use chrono::{Local, Timelike};
use std::collections::HashSet;

use crate::solar::{today_solar_times, SolarTimes};
use crate::{ScheduleTrigger, SolarLocationConfig, TimeAdjustmentRule};

/// A scheduled brightness adjustment triggered at the current local minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledAction {
    pub rule_id: String,
    pub monitor_id: Option<String>,
    pub brightness: u32,
    pub transition_secs: u32,
}

/// Parses `"HH:MM"` into minutes since midnight (`0..1440`).
pub fn parse_hhmm(hhmm: &str) -> Option<u32> {
    let mut parts = hhmm.trim().split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    if h < 24 && m < 60 && parts.next().is_none() {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Resolves a rule's trigger time in minutes since midnight (`0..1440`), applying solar offsets.
pub fn resolve_rule_minutes(rule: &TimeAdjustmentRule, solar: Option<SolarTimes>) -> Option<u32> {
    match rule.trigger {
        ScheduleTrigger::FixedTime => parse_hhmm(&rule.time_hhmm),
        ScheduleTrigger::Sunrise => {
            let base = solar?.sunrise_minutes as i32;
            let offset = rule.solar_offset_minutes.clamp(-180, 180);
            Some((base + offset).rem_euclid(1440) as u32)
        }
        ScheduleTrigger::Sunset => {
            let base = solar?.sunset_minutes as i32;
            let offset = rule.solar_offset_minutes.clamp(-180, 180);
            Some((base + offset).rem_euclid(1440) as u32)
        }
    }
}

/// Stateful minute-level scheduler that ensures each rule fires once per matching local minute.
#[derive(Default)]
pub struct TimeScheduler {
    last_minute_key: String,
    fired_ids: HashSet<String>,
}

impl TimeScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates enabled fixed-time rules against current local time.
    pub fn poll(&mut self, rules: &[TimeAdjustmentRule]) -> Vec<ScheduledAction> {
        let now = Local::now();
        let current_hhmm = format!("{:02}:{:02}", now.hour(), now.minute());
        self.poll_at(&current_hhmm, rules)
    }

    /// Evaluates enabled fixed-time and NOAA sunrise/sunset rules against current local time.
    pub fn poll_with_location(
        &mut self,
        rules: &[TimeAdjustmentRule],
        location: &SolarLocationConfig,
    ) -> Vec<ScheduledAction> {
        let now = Local::now();
        let minute_of_day = now.hour() * 60 + now.minute();
        let minute_key = format!("{:02}:{:02}", now.hour(), now.minute());
        let needs_solar = rules
            .iter()
            .any(|r| r.enabled && r.trigger != ScheduleTrigger::FixedTime);
        let solar = if needs_solar {
            today_solar_times(location)
        } else {
            None
        };
        self.poll_at_minute(&minute_key, minute_of_day, rules, solar)
    }

    /// Deterministic fixed-time version for unit testing with an explicit `"HH:MM"` string.
    pub fn poll_at(
        &mut self,
        current_hhmm: &str,
        rules: &[TimeAdjustmentRule],
    ) -> Vec<ScheduledAction> {
        let Some(minute_of_day) = parse_hhmm(current_hhmm) else {
            return Vec::new();
        };
        self.poll_at_minute(current_hhmm, minute_of_day, rules, None)
    }

    /// Deterministic full version for unit testing fixed-time and solar rules.
    pub fn poll_at_minute(
        &mut self,
        minute_key: &str,
        minute_of_day: u32,
        rules: &[TimeAdjustmentRule],
        solar: Option<SolarTimes>,
    ) -> Vec<ScheduledAction> {
        if self.last_minute_key != minute_key {
            self.last_minute_key = minute_key.to_string();
            self.fired_ids.clear();
        }

        let target_min = minute_of_day % 1440;
        let mut due = Vec::new();
        for rule in rules {
            if !rule.enabled {
                continue;
            }
            if resolve_rule_minutes(rule, solar) != Some(target_min) {
                continue;
            }
            if self.fired_ids.insert(rule.id.clone()) {
                due.push(ScheduledAction {
                    rule_id: rule.id.clone(),
                    monitor_id: rule.monitor_id.clone(),
                    brightness: rule.brightness.min(100),
                    transition_secs: rule.transition_secs.min(600),
                });
            }
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fires_once_per_matching_minute() {
        let rules = vec![TimeAdjustmentRule {
            id: "night".into(),
            enabled: true,
            trigger: ScheduleTrigger::FixedTime,
            time_hhmm: "21:30".into(),
            solar_offset_minutes: 0,
            brightness: 25,
            transition_secs: 60,
            monitor_id: None,
        }];
        let mut sched = TimeScheduler::new();
        assert_eq!(sched.poll_at("21:29", &rules).len(), 0);
        let first = sched.poll_at("21:30", &rules);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].brightness, 25);
        assert_eq!(first[0].transition_secs, 60);
        // Same minute should not double-fire
        assert_eq!(sched.poll_at("21:30", &rules).len(), 0);
    }

    #[test]
    fn evaluates_solar_sunrise_sunset_and_midnight_wrap_offsets() {
        let solar = Some(SolarTimes {
            sunrise_minutes: 20,        // 00:20
            sunset_minutes: 23 * 60 + 40, // 23:40
        });
        let rules = vec![
            TimeAdjustmentRule {
                id: "dawn".into(),
                enabled: true,
                trigger: ScheduleTrigger::Sunrise,
                solar_offset_minutes: -30, // wraps to 23:50
                brightness: 60,
                transition_secs: 120,
                ..Default::default()
            },
            TimeAdjustmentRule {
                id: "dusk".into(),
                enabled: true,
                trigger: ScheduleTrigger::Sunset,
                solar_offset_minutes: 30, // wraps to 00:10
                brightness: 20,
                transition_secs: 90,
                ..Default::default()
            },
        ];
        let mut sched = TimeScheduler::new();
        let dawn = sched.poll_at_minute("23:50", 23 * 60 + 50, &rules, solar);
        assert_eq!(dawn.len(), 1);
        assert_eq!(dawn[0].rule_id, "dawn");
        assert_eq!(dawn[0].transition_secs, 120);

        let dusk = sched.poll_at_minute("00:10", 10, &rules, solar);
        assert_eq!(dusk.len(), 1);
        assert_eq!(dusk[0].rule_id, "dusk");
        assert_eq!(dusk[0].brightness, 20);
        assert_eq!(dusk[0].transition_secs, 90);
    }

    #[test]
    fn ignores_solar_rules_when_solar_times_unavailable() {
        let rules = vec![TimeAdjustmentRule {
            id: "polar".into(),
            enabled: true,
            trigger: ScheduleTrigger::Sunrise,
            solar_offset_minutes: 0,
            brightness: 70,
            ..Default::default()
        }];
        let mut sched = TimeScheduler::new();
        assert!(sched.poll_at_minute("06:00", 360, &rules, None).is_empty());
    }
}
