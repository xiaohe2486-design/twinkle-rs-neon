//! Hardware probe CLI for verifying DDC/CI, MCCS Capabilities & WMI display detection on Windows.
//!
//! Usage:
//!   probe.exe                         # List all displays and current brightness
//!   probe.exe --verbose               # Include raw VCP values & MCCS capabilities strings
//!   probe.exe set <idx> <0-100>       # Set brightness for display at index <idx>

use std::env;
use std::thread;
use std::time::Duration;
use twinkle_core::{ddc, display_config, MonitorBackend, MonitorCapabilities, MonitorManager};

const PROBE_VCP_CODES: &[(u8, &str)] = &[
    (0x10, "Brightness"),
    (0x12, "Contrast"),
    (0x60, "InputSource"),
    (0x62, "Volume"),
    (0xD6, "PowerMode"),
];

fn main() {
    let args: Vec<String> = env::args().collect();
    let verbose = args.iter().any(|a| a == "--verbose" || a == "-v");
    let positional: Vec<&str> = args
        .iter()
        .skip(1)
        .map(String::as_str)
        .filter(|a| *a != "--verbose" && *a != "-v")
        .collect();

    if verbose {
        println!("=== DisplayConfig Targets (EDID / HDR / SDR) ===");
        match display_config::enumerate_display_targets() {
            Ok(targets) => {
                for (i, t) in targets.iter().enumerate() {
                    println!(
                        "  [T{i}] name='{}' gdi={} internal={} hdr_supported={} hdr_enabled={} sdr_pct={:?} stable_id={}",
                        t.friendly_name,
                        t.gdi_device_name,
                        t.is_internal,
                        t.hdr_supported,
                        t.hdr_enabled,
                        t.sdr_white_level_pct,
                        t.stable_id
                    );
                }
            }
            Err(e) => println!("  <unavailable: {e}>"),
        }
    }

    let manager = MonitorManager::new(50);

    println!("Scanning Windows displays (WMI + DDC/CI + HDR/SDR)...");
    let monitors = manager.refresh();

    if monitors.is_empty() {
        println!("No controllable WMI or DDC/CI displays found.");
        return;
    }

    for (idx, m) in monitors.iter().enumerate() {
        println!(
            "[{idx}] {} | backend={:?} | brightness={}% (min={}, max={}) | hdr={}/{} | sdr={:?} | primary={} | id={}",
            m.name,
            m.backend,
            m.brightness,
            m.min_brightness,
            m.max_brightness,
            m.hdr_supported,
            m.hdr_enabled,
            m.sdr_brightness,
            m.is_primary,
            m.id
        );
        if m.contrast.is_some() || m.volume.is_some() || m.input_source.is_some() {
            println!(
                "    contrast={:?} volume={:?} input=0x{:02X}",
                m.contrast,
                m.volume,
                m.input_source.unwrap_or(0)
            );
        }

        if verbose && m.backend == MonitorBackend::DdcCi {
            println!("    --- Raw VCP Probe ---");
            for &(code, label) in PROBE_VCP_CODES {
                match ddc::probe_vcp_raw(&m.id, code) {
                    Ok(v) if code == 0x60 => {
                        println!(
                            "    VCP 0x{code:02X} ({label}): current={} (0x{:04X}, low=0x{:02X}) max={} (0x{:04X})",
                            v.current,
                            v.current,
                            v.current & 0xFF,
                            v.max,
                            v.max
                        );
                    }
                    Ok(v) => {
                        println!(
                            "    VCP 0x{code:02X} ({label}): current={} max={}",
                            v.current, v.max
                        );
                    }
                    Err(e) => {
                        println!("    VCP 0x{code:02X} ({label}): <unavailable: {e}>");
                    }
                }
            }

            println!("    --- MCCS Capabilities ---");
            match ddc::get_capabilities_string(&m.id) {
                Ok(raw) => {
                    println!("    raw: {raw}");
                    let caps = MonitorCapabilities::parse(&raw);
                    println!(
                        "    parsed: model={:?} mccs_ver={:?} vcp_count={}",
                        caps.model,
                        caps.mccs_version,
                        caps.vcp_features.len()
                    );
                    let codes: Vec<String> = caps
                        .vcp_features
                        .keys()
                        .map(|c| format!("0x{c:02X}"))
                        .collect();
                    if !codes.is_empty() {
                        println!("    vcp_codes: {}", codes.join(", "));
                    }
                    let inputs = caps.input_sources();
                    if !inputs.is_empty() {
                        let fmt_inputs: Vec<String> =
                            inputs.iter().map(|c| format!("0x{c:02X}")).collect();
                        println!("    input_sources (0x60): {}", fmt_inputs.join(", "));
                    }
                }
                Err(e) => {
                    println!("    <unavailable: {e}>");
                }
            }
        }
    }

    if positional.len() == 3 && positional[0] == "set" {
        if let (Ok(idx), Ok(val)) = (positional[1].parse::<usize>(), positional[2].parse::<u32>()) {
            if let Some(target) = monitors.get(idx) {
                println!("Setting [{}] {} brightness to {}%...", idx, target.name, val);
                if let Err(e) = manager.set_brightness(&target.id, val) {
                    eprintln!("Error: {e}");
                } else {
                    // Allow debounced writer thread to flush
                    thread::sleep(Duration::from_millis(300));
                    println!("Done.");
                }
            } else {
                eprintln!("Invalid monitor index: {idx}");
            }
        }
    }

    manager.shutdown();
}
