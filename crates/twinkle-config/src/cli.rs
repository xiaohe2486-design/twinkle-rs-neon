//! Zero-dependency CLI argument parser compatible with Twinkle Tray flags.
//!
//! Supported flags (case-insensitive, `--Flag Value` or `--Flag=Value`):
//!   `--List`, `--MonitorNum <1-based>`, `--MonitorID <id/substr>`, `--All`,
//!   `--Set <0..=100>`, `--Offset <delta>`, `--VCP <code:val>`,
//!   `--Overlay`, `--Panel`, `--minimized` / `-m`, `--safe-mode`, `--help` / `-h`.

/// Parsed CLI command options.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOptions {
    pub list: bool,
    pub monitor_num: Option<usize>,
    pub monitor_id: Option<String>,
    pub all: bool,
    pub set_brightness: Option<u32>,
    pub offset_brightness: Option<i32>,
    pub vcp: Option<(u8, u32)>,
    pub overlay: bool,
    pub panel: bool,
    pub minimized: bool,
    pub safe_mode: bool,
    pub help: bool,
}

impl CliOptions {
    /// Returns `true` if any monitor brightness or VCP write flag was specified.
    pub fn has_hardware_action(&self) -> bool {
        self.set_brightness.is_some() || self.offset_brightness.is_some() || self.vcp.is_some()
    }

    /// Returns `true` if any forwarded CLI action requires execution inside a running instance.
    pub fn has_runtime_action(&self) -> bool {
        self.has_hardware_action() || self.overlay || self.panel
    }
}

/// Minimal monitor metadata needed for pure CLI target resolution.
#[derive(Debug, Clone)]
pub struct CliMonitorTarget {
    pub id: String,
    pub name: String,
    pub custom_name: Option<String>,
    pub hidden: bool,
    pub order: i32,
}

fn parse_u8_auto(raw: &str) -> Result<u8, String> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(hex) = s.strip_prefix("0x") {
        u8::from_str_radix(hex, 16).map_err(|_| format!("invalid hex VCP code: {raw}"))
    } else {
        s.parse::<u8>()
            .map_err(|_| format!("invalid VCP code: {raw}"))
    }
}

fn parse_u32_auto(raw: &str) -> Result<u32, String> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(hex) = s.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).map_err(|_| format!("invalid hex VCP value: {raw}"))
    } else {
        s.parse::<u32>()
            .map_err(|_| format!("invalid VCP value: {raw}"))
    }
}

fn parse_vcp_pair(raw: &str) -> Result<(u8, u32), String> {
    let sep = if raw.contains(':') {
        ':'
    } else if raw.contains(',') {
        ','
    } else {
        return Err(format!("expected `code:value` for --VCP, got `{raw}`"));
    };
    let (a, b) = raw
        .split_once(sep)
        .ok_or_else(|| format!("invalid --VCP pair: {raw}"))?;
    Ok((parse_u8_auto(a)?, parse_u32_auto(b)?))
}

/// Parses process arguments (including `argv[0]`) into `CliOptions`.
pub fn parse_cli_args(args: &[String]) -> Result<CliOptions, String> {
    let mut opts = CliOptions::default();
    let mut i = 1usize;

    while i < args.len() {
        let token = &args[i];
        let (flag_raw, inline_val) = match token.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (token.as_str(), None),
        };
        let flag = flag_raw.to_ascii_lowercase();

        let next_val = |idx: &mut usize, inline: Option<&str>, name: &str| -> Result<String, String> {
            if let Some(v) = inline {
                return Ok(v.to_string());
            }
            *idx += 1;
            args.get(*idx)
                .cloned()
                .ok_or_else(|| format!("missing value for {name}"))
        };

        match flag.as_str() {
            "--list" => opts.list = true,
            "--all" => opts.all = true,
            "--overlay" => opts.overlay = true,
            "--panel" => opts.panel = true,
            "--minimized" | "-m" => opts.minimized = true,
            "--safe-mode" => opts.safe_mode = true,
            "--help" | "-h" => opts.help = true,
            "--monitornum" => {
                let raw = next_val(&mut i, inline_val, "--MonitorNum")?;
                let num = raw
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --MonitorNum: {raw}"))?;
                if num == 0 {
                    return Err("--MonitorNum is 1-based and must be >= 1".to_string());
                }
                opts.monitor_num = Some(num);
            }
            "--monitorid" => {
                opts.monitor_id = Some(next_val(&mut i, inline_val, "--MonitorID")?);
            }
            "--set" => {
                let raw = next_val(&mut i, inline_val, "--Set")?;
                let val = raw
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --Set value: {raw}"))?;
                opts.set_brightness = Some(val.min(100));
            }
            "--offset" => {
                let raw = next_val(&mut i, inline_val, "--Offset")?;
                let delta = raw
                    .parse::<i32>()
                    .map_err(|_| format!("invalid --Offset value: {raw}"))?;
                opts.offset_brightness = Some(delta.clamp(-100, 100));
            }
            "--vcp" => {
                let first = next_val(&mut i, inline_val, "--VCP")?;
                if first.contains(':') || first.contains(',') {
                    opts.vcp = Some(parse_vcp_pair(&first)?);
                } else {
                    let second = next_val(&mut i, None, "--VCP <value>")?;
                    opts.vcp = Some((parse_u8_auto(&first)?, parse_u32_auto(&second)?));
                }
            }
            _ if token.starts_with('-') => {
                return Err(format!(
                    "unknown option `{token}` (run with --help for usage)"
                ));
            }
            _ => {
                // Ignore non-flag positional tokens passed by OS desktop launchers.
            }
        }
        i += 1;
    }

    Ok(opts)
}

/// Resolves target monitor IDs from sorted visible displays according to CLI selectors.
pub fn resolve_cli_targets(monitors: &[CliMonitorTarget], opts: &CliOptions) -> Vec<String> {
    let mut visible: Vec<&CliMonitorTarget> = monitors.iter().filter(|m| !m.hidden).collect();
    visible.sort_by_key(|m| m.order);

    if let Some(needle_raw) = opts.monitor_id.as_deref() {
        let needle = needle_raw.trim().to_ascii_lowercase();
        if !needle.is_empty() {
            if let Some(exact) = monitors.iter().find(|m| m.id.to_ascii_lowercase() == needle) {
                return vec![exact.id.clone()];
            }
            let partial: Vec<String> = monitors
                .iter()
                .filter(|m| {
                    m.id.to_ascii_lowercase().contains(&needle)
                        || m.name.to_ascii_lowercase().contains(&needle)
                        || m.custom_name
                            .as_deref()
                            .is_some_and(|c| c.to_ascii_lowercase().contains(&needle))
                })
                .map(|m| m.id.clone())
                .collect();
            return partial;
        }
    }

    if let Some(num) = opts.monitor_num {
        return visible
            .get(num.saturating_sub(1))
            .map(|m| vec![m.id.clone()])
            .unwrap_or_default();
    }

    // --All or omitted selector targets all visible monitors.
    let _ = opts.all;
    visible.into_iter().map(|m| m.id.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_string()).collect()
    }

    #[test]
    fn parses_all_cli_flags_including_negative_offset_and_vcp_formats() {
        let opts = parse_cli_args(&s(&[
            "twinkle-rs.exe",
            "--MonitorNum",
            "2",
            "--Offset",
            "-15",
            "--Overlay",
            "--Panel",
            "--safe-mode",
        ]))
        .unwrap();
        assert_eq!(opts.monitor_num, Some(2));
        assert_eq!(opts.offset_brightness, Some(-15));
        assert!(opts.overlay);
        assert!(opts.panel);
        assert!(opts.safe_mode);
        assert!(opts.has_hardware_action());

        let eq = parse_cli_args(&s(&[
            "twinkle-rs.exe",
            "--MonitorID=DEL4226",
            "--Set=120",
            "--VCP=0x60:0x11",
        ]))
        .unwrap();
        assert_eq!(eq.monitor_id.as_deref(), Some("DEL4226"));
        assert_eq!(eq.set_brightness, Some(100));
        assert_eq!(eq.vcp, Some((0x60, 0x11)));

        let two_arg_vcp = parse_cli_args(&s(&["twinkle-rs.exe", "--All", "--VCP", "0x62", "45"]))
            .unwrap();
        assert!(two_arg_vcp.all);
        assert_eq!(two_arg_vcp.vcp, Some((0x62, 45)));

        let comma_vcp = parse_cli_args(&s(&["twinkle-rs.exe", "--vcp", "96,15"])).unwrap();
        assert_eq!(comma_vcp.vcp, Some((96, 15)));
    }

    #[test]
    fn rejects_invalid_numeric_flags() {
        assert!(parse_cli_args(&s(&["app", "--MonitorNum", "0"])).is_err());
        assert!(parse_cli_args(&s(&["app", "--Set", "abc"])).is_err());
        assert!(parse_cli_args(&s(&["app", "--VCP", "0x60"])).is_err());
        assert!(parse_cli_args(&s(&["app", "--invalid-flag"])).is_err());
    }

    #[test]
    fn resolves_targets_by_id_number_and_all_respecting_hidden_and_order() {
        let mons = vec![
            CliMonitorTarget {
                id: "ddc::b".into(),
                name: "Dell U2723QE".into(),
                custom_name: Some("Left Desk".into()),
                hidden: false,
                order: 1,
            },
            CliMonitorTarget {
                id: "ddc::hid".into(),
                name: "Hidden".into(),
                custom_name: None,
                hidden: true,
                order: 0,
            },
            CliMonitorTarget {
                id: "wmi::a".into(),
                name: "Internal Panel".into(),
                custom_name: None,
                hidden: false,
                order: 0,
            },
        ];

        assert_eq!(
            resolve_cli_targets(&mons, &CliOptions { monitor_num: Some(1), ..Default::default() }),
            vec!["wmi::a"]
        );
        assert_eq!(
            resolve_cli_targets(&mons, &CliOptions { monitor_num: Some(2), ..Default::default() }),
            vec!["ddc::b"]
        );
        assert_eq!(
            resolve_cli_targets(
                &mons,
                &CliOptions { monitor_id: Some("left desk".into()), ..Default::default() }
            ),
            vec!["ddc::b"]
        );
        assert_eq!(
            resolve_cli_targets(&mons, &CliOptions { all: true, ..Default::default() }),
            vec!["wmi::a", "ddc::b"]
        );
    }
}
