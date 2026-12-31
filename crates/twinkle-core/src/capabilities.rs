//! Pure-Rust parser for VESA MCCS DDC/CI Capabilities strings.
//!
//! Example input from `CapabilitiesRequestAndCapabilitiesReply`:
//! `(prot(monitor)type(LCD)model(U2723QE)cmds(...)vcp(02 04 10 12 60(0F 11 12 1B) D6(01 04 05))mccs_ver(2.2))`

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Parsed representation of a monitor's DDC/CI capabilities reply.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorCapabilities {
    pub raw: String,
    pub protocol: Option<String>,
    pub display_type: Option<String>,
    pub model: Option<String>,
    pub mccs_version: Option<String>,
    /// Map of supported VCP code -> discrete supported values (empty for continuous controls).
    pub vcp_features: BTreeMap<u8, Vec<u32>>,
}

impl MonitorCapabilities {
    /// Parses a raw MCCS capabilities string tolerating NUL bytes, whitespace,
    /// mixed hex casing, missing sections, and truncated/unbalanced parentheses.
    pub fn parse(raw: &str) -> Self {
        let cleaned = raw.trim_matches(|c: char| c.is_ascii_control() || c.is_whitespace());
        let mut caps = Self {
            raw: cleaned.to_string(),
            ..Default::default()
        };

        if cleaned.is_empty() {
            return caps;
        }

        // Unwrap an outer `(...)` envelope if present.
        let inner = strip_outer_parens(cleaned);
        let pairs = parse_key_values(inner);

        for (key, value) in pairs {
            match key.to_ascii_lowercase().as_str() {
                "prot" => caps.protocol = non_empty_opt(&value),
                "type" => caps.display_type = non_empty_opt(&value),
                "model" => caps.model = non_empty_opt(&value),
                "mccs_ver" => caps.mccs_version = non_empty_opt(&value),
                "vcp" => caps.vcp_features = parse_vcp_section(&value),
                _ => {}
            }
        }

        caps
    }

    /// Returns true if the capabilities string declares support for `code`.
    pub fn supports_vcp(&self, code: u8) -> bool {
        self.vcp_features.contains_key(&code)
    }

    /// Returns discrete input source codes advertised under VCP `0x60`.
    pub fn input_sources(&self) -> Vec<u32> {
        self.vcp_features.get(&0x60).cloned().unwrap_or_default()
    }
}

fn non_empty_opt(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn strip_outer_parens(s: &str) -> &str {
    let trimmed = s.trim();
    let Some(after_open) = trimmed.strip_prefix('(') else {
        return trimmed;
    };

    let mut depth = 1usize;
    for (idx, ch) in after_open.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    // Only unwrap if this closing paren matches the very end.
                    if after_open[idx + 1..].trim().is_empty() {
                        return &after_open[..idx];
                    }
                    return trimmed;
                }
            }
            _ => {}
        }
    }

    // Truncated string without matching trailing `)`.
    after_open
}

/// Scans top-level `key(value)` tokens, returning inner content even if final `)` is missing.
fn parse_key_values(input: &str) -> Vec<(String, String)> {
    let mut results = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b')') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'(' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key = input[key_start..i].trim();

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'(' {
            continue;
        }

        // Advance past opening `(`.
        i += 1;
        let val_start = i;
        let mut depth = 1usize;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            if depth > 0 {
                i += 1;
            }
        }
        let val_end = i;
        if i < bytes.len() && bytes[i] == b')' {
            i += 1;
        }

        if !key.is_empty() {
            results.push((key.to_string(), input[val_start..val_end].to_string()));
        }
    }

    results
}

/// Parses the contents of `vcp(...)`, e.g. `02 04 10 12 60(0F 11 12 1B) D6(01 04 05)`.
fn parse_vcp_section(section: &str) -> BTreeMap<u8, Vec<u32>> {
    let mut map: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
    let bytes = section.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b')') {
            i += 1;
        }
        let code_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'(' && bytes[i] != b')' {
            i += 1;
        }
        let token = &section[code_start..i];
        if token.is_empty() {
            if i < bytes.len() && bytes[i] == b'(' {
                // Orphan parenthesis block; skip safely.
                i += 1;
                let mut depth = 1usize;
                while i < bytes.len() && depth > 0 {
                    match bytes[i] {
                        b'(' => depth += 1,
                        b')' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
            }
            continue;
        }

        let parsed_code = u8::from_str_radix(token, 16).ok();

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let mut discrete_values = Vec::new();
        if i < bytes.len() && bytes[i] == b'(' {
            i += 1;
            let vals_start = i;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    i += 1;
                }
            }
            let vals_slice = &section[vals_start..i];
            if i < bytes.len() && bytes[i] == b')' {
                i += 1;
            }
            for vtok in vals_slice.split_whitespace() {
                if let Ok(val) = u32::from_str_radix(vtok, 16) {
                    discrete_values.push(val);
                }
            }
        }

        if let Some(code) = parsed_code {
            map.entry(code)
                .and_modify(|existing| {
                    if !discrete_values.is_empty() {
                        *existing = discrete_values.clone();
                    }
                })
                .or_insert(discrete_values);
        }
    }

    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_dell_lg_mccs_22_string() {
        let raw = "(prot(monitor)type(LCD)model(U2723QE)cmds(01 02 03 07 0C E3 F3)vcp(02 04 05 08 10 12 14(05 08 0B 0C) 60(0F 11 12 1B) 62 8D(01 02) D6(01 04 05))mswhql(1)asset_eep(40)mccs_ver(2.2))";
        let caps = MonitorCapabilities::parse(raw);

        assert_eq!(caps.protocol.as_deref(), Some("monitor"));
        assert_eq!(caps.display_type.as_deref(), Some("LCD"));
        assert_eq!(caps.model.as_deref(), Some("U2723QE"));
        assert_eq!(caps.mccs_version.as_deref(), Some("2.2"));
        assert!(caps.supports_vcp(0x10));
        assert!(caps.supports_vcp(0x12));
        assert!(caps.supports_vcp(0x62));
        assert!(!caps.supports_vcp(0x99));
        assert_eq!(caps.input_sources(), vec![0x0F, 0x11, 0x12, 0x1B]);
        assert_eq!(caps.vcp_features.get(&0xD6), Some(&vec![0x01, 0x04, 0x05]));
        assert_eq!(caps.vcp_features.get(&0x10), Some(&vec![]));
    }

    #[test]
    fn handles_lowercase_hex_extra_spaces_and_nul_bytes() {
        let raw = "\0 ( prot(monitor)  model(  LG 27GP850 )  vcp( 10  12   60( 0f  11  12 )  d6(01 05) ) mccs_ver(2.1) ) \0\r\n";
        let caps = MonitorCapabilities::parse(raw);

        assert_eq!(caps.model.as_deref(), Some("LG 27GP850"));
        assert_eq!(caps.mccs_version.as_deref(), Some("2.1"));
        assert!(caps.supports_vcp(0x10));
        assert!(caps.supports_vcp(0x12));
        assert_eq!(caps.input_sources(), vec![0x0F, 0x11, 0x12]);
        assert_eq!(caps.vcp_features.get(&0xD6), Some(&vec![0x01, 0x05]));
    }

    #[test]
    fn handles_missing_vcp_section() {
        let raw = "(prot(monitor)type(LCD)model(NoVcpDisplay)mccs_ver(2.0))";
        let caps = MonitorCapabilities::parse(raw);

        assert_eq!(caps.model.as_deref(), Some("NoVcpDisplay"));
        assert!(caps.vcp_features.is_empty());
        assert!(!caps.supports_vcp(0x10));
        assert!(caps.input_sources().is_empty());
    }

    #[test]
    fn tolerates_truncated_and_unbalanced_parentheses() {
        let raw = "(prot(monitor)model(Broken)vcp(10 12 60(0F 11";
        let caps = MonitorCapabilities::parse(raw);

        assert_eq!(caps.protocol.as_deref(), Some("monitor"));
        assert_eq!(caps.model.as_deref(), Some("Broken"));
        assert!(caps.supports_vcp(0x10));
        assert!(caps.supports_vcp(0x12));
        assert_eq!(caps.input_sources(), vec![0x0F, 0x11]);
    }

    #[test]
    fn handles_empty_and_garbage_input() {
        let empty = MonitorCapabilities::parse("   \0\n ");
        assert_eq!(empty.raw, "");
        assert!(empty.vcp_features.is_empty());

        let garbage = MonitorCapabilities::parse("not a capabilities string");
        assert!(garbage.model.is_none());
        assert!(garbage.vcp_features.is_empty());
    }

    #[test]
    fn preserves_custom_and_high_byte_vcp_codes() {
        let raw = "(prot(monitor)vcp(10 E0 E3(01 02) F0(00 0A FF) ZZ))";
        let caps = MonitorCapabilities::parse(raw);

        assert!(caps.supports_vcp(0xE0));
        assert_eq!(caps.vcp_features.get(&0xE3), Some(&vec![0x01, 0x02]));
        assert_eq!(caps.vcp_features.get(&0xF0), Some(&vec![0x00, 0x0A, 0xFF]));
        assert_eq!(caps.vcp_features.len(), 4);
    }
}
