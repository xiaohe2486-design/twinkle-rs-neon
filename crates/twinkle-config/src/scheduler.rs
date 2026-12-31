//! Time-of-day brightness rule evaluator (Twinkle Tray Time Adjustments).

use chrono::{Local, Timelike};
use std::collections::HashSet;

use crate::TimeAdjustmentRule;

/// A scheduled brightness adjustment triggered at the current local minute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledAction {
    pub rule_id: String,
    pub monitor_id: Option<String>,
    pub brightness: u32,
}

/// Stateful minute-level scheduler that ensures each rule fires once per matching HH:MM.
#[derive(Default)]
pub struct TimeScheduler {
    last_minute_key: String,
    fired_ids: HashSet<String>,
}

impl TimeScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates enabled rules against current local time and returns newly due actions.
    pub fn poll(&mut self, rules: &[TimeAdjustmentRule]) -> Vec<ScheduledAction> {
        let now = Local::now();
        let current_hhmm = format!("{:02}:{:02}", now.hour(), now.minute());
        self.poll_at(&current_hhmm, rules)
    }

    /// Deterministic version for unit testing with an explicit `"HH:MM"` clock string.
    pub fn poll_at(
        &mut self,
        current_hhmm: &str,
        rules: &[TimeAdjustmentRule],
    ) -> Vec<ScheduledAction> {
        if self.last_minute_key != current_hhmm {
            self.last_minute_key = current_hhmm.to_string();
            self.fired_ids.clear();
        }

        let mut due = Vec::new();
        for rule in rules {
            if !rule.enabled || rule.time_hhmm != current_hhmm {
                continue;
            }
            if self.fired_ids.insert(rule.id.clone()) {
                due.push(ScheduledAction {
                    rule_id: rule.id.clone(),
                    monitor_id: rule.monitor_id.clone(),
                    brightness: rule.brightness.min(100),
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
            time_hhmm: "21:30".into(),
            brightness: 25,
            monitor_id: None,
        }];
        let mut sched = TimeScheduler::new();
        assert_eq!(sched.poll_at("21:29", &rules).len(), 0);
        let first = sched.poll_at("21:30", &rules);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].brightness, 25);
        // Same minute should not double-fire
        assert_eq!(sched.poll_at("21:30", &rules).len(), 0);
    }
}
