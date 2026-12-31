//! Per-application foreground brightness profiles and restore state machine.

use std::collections::HashMap;

use crate::AppProfileRule;

/// Result of evaluating a foreground application transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileAction {
    NoChange,
    Apply {
        rule_id: String,
        monitor_id: Option<String>,
        brightness: u32,
    },
    Restore(HashMap<String, u32>),
}

/// Extracts the lowercase file basename from a Windows or POSIX executable path.
pub fn exe_basename(exe_path: &str) -> &str {
    exe_path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(exe_path)
}

/// Returns `true` when the executable belongs to Twinkle RS itself (ignored to avoid self-revert).
pub fn is_self_process(exe_path: &str) -> bool {
    let base = exe_basename(exe_path).to_ascii_lowercase();
    base == "twinkle-rs.exe" || base == "twinkle-rs"
}

/// Finds the first enabled rule matching `exe_path` by case-insensitive basename or full-path substring.
pub fn match_profile<'a>(rules: &'a [AppProfileRule], exe_path: &str) -> Option<&'a AppProfileRule> {
    let base = exe_basename(exe_path).to_ascii_lowercase();
    let full = exe_path.to_ascii_lowercase();
    rules.iter().find(|r| {
        if !r.enabled {
            return false;
        }
        let needle = r.process_name.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return false;
        }
        if base == needle || base.strip_suffix(".exe") == Some(needle.as_str()) {
            return true;
        }
        full.contains(&needle)
    })
}

/// Stateful tracker remembering pre-profile brightness levels across direct A -> B switches.
#[derive(Debug, Default)]
pub struct AppProfileEngine {
    active_rule_id: Option<String>,
    saved_levels: Option<HashMap<String, u32>>,
}

impl AppProfileEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_rule_id(&self) -> Option<&str> {
        self.active_rule_id.as_deref()
    }

    pub fn reset(&mut self) {
        self.active_rule_id = None;
        self.saved_levels = None;
    }

    /// Evaluates a foreground executable change and emits an apply or restore action.
    pub fn on_foreground_change(
        &mut self,
        exe_path: &str,
        rules: &[AppProfileRule],
        restore_previous: bool,
        current_levels: &HashMap<String, u32>,
    ) -> ProfileAction {
        if exe_path.trim().is_empty() || is_self_process(exe_path) {
            return ProfileAction::NoChange;
        }

        if let Some(rule) = match_profile(rules, exe_path) {
            if self.active_rule_id.as_deref() == Some(rule.id.as_str()) {
                return ProfileAction::NoChange;
            }
            // Keep original pre-profile snapshot when jumping directly from profile A to B.
            if self.active_rule_id.is_none() && restore_previous {
                self.saved_levels = Some(current_levels.clone());
            } else if !restore_previous {
                self.saved_levels = None;
            }
            self.active_rule_id = Some(rule.id.clone());
            ProfileAction::Apply {
                rule_id: rule.id.clone(),
                monitor_id: rule.monitor_id.clone(),
                brightness: rule.brightness.min(100),
            }
        } else if self.active_rule_id.take().is_some() {
            if restore_previous {
                if let Some(prev) = self.saved_levels.take() {
                    return ProfileAction::Restore(prev);
                }
            }
            self.saved_levels = None;
            ProfileAction::NoChange
        } else {
            ProfileAction::NoChange
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(v: u32) -> HashMap<String, u32> {
        let mut m = HashMap::new();
        m.insert("m1".to_string(), v);
        m
    }

    fn rule(id: &str, proc_name: &str, brightness: u32, enabled: bool) -> AppProfileRule {
        AppProfileRule {
            id: id.into(),
            enabled,
            process_name: proc_name.into(),
            brightness,
            monitor_id: None,
        }
    }

    #[test]
    fn matches_case_insensitive_basename_stem_and_substring() {
        let rules = vec![
            rule("r-off", "disabled.exe", 10, false),
            rule("r-code", "Code.exe", 45, true),
            rule("r-game", "cyberpunk", 90, true),
        ];
        assert!(match_profile(&rules, r"C:\Apps\disabled.exe").is_none());
        assert_eq!(
            match_profile(&rules, r"C:\Program Files\Microsoft VS Code\code.exe")
                .map(|r| r.id.as_str()),
            Some("r-code")
        );
        assert_eq!(
            match_profile(&rules, r"D:\Games\Cyberpunk2077\bin\game.exe")
                .map(|r| r.id.as_str()),
            Some("r-game")
        );
        assert!(is_self_process(r"C:\Tools\Twinkle-RS.EXE"));
    }

    #[test]
    fn preserves_original_levels_across_profile_switch_and_ignores_self() {
        let rules = vec![rule("a", "code.exe", 40, true), rule("b", "game.exe", 95, true)];
        let mut engine = AppProfileEngine::new();

        // Enter profile A from baseline 65%.
        assert_eq!(
            engine.on_foreground_change(r"C:\code.exe", &rules, true, &levels(65)),
            ProfileAction::Apply {
                rule_id: "a".into(),
                monitor_id: None,
                brightness: 40,
            }
        );
        // Self-process click is completely ignored.
        assert_eq!(
            engine.on_foreground_change(r"C:\twinkle-rs.exe", &rules, true, &levels(40)),
            ProfileAction::NoChange
        );
        // Same app focus again is a no-op.
        assert_eq!(
            engine.on_foreground_change(r"C:\code.exe", &rules, true, &levels(40)),
            ProfileAction::NoChange
        );
        // Switch directly A -> B; original saved baseline (65%) must remain intact.
        assert_eq!(
            engine.on_foreground_change(r"C:\game.exe", &rules, true, &levels(40)),
            ProfileAction::Apply {
                rule_id: "b".into(),
                monitor_id: None,
                brightness: 95,
            }
        );
        // Leave to unprofiled app -> restores original 65%.
        assert_eq!(
            engine.on_foreground_change(r"C:\notepad.exe", &rules, true, &levels(95)),
            ProfileAction::Restore(levels(65))
        );
    }

    #[test]
    fn skips_restore_when_restore_previous_is_disabled() {
        let rules = vec![rule("a", "vlc.exe", 80, true)];
        let mut engine = AppProfileEngine::new();
        assert!(matches!(
            engine.on_foreground_change("vlc.exe", &rules, false, &levels(30)),
            ProfileAction::Apply { .. }
        ));
        assert_eq!(
            engine.on_foreground_change("explorer.exe", &rules, false, &levels(80)),
            ProfileAction::NoChange
        );
    }
}
