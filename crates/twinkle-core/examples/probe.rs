//! Hardware probe CLI for verifying DDC/CI & WMI display detection on Windows.
//!
//! Usage:
//!   probe.exe                   # List all displays and current brightness
//!   probe.exe set <idx> <0-100> # Set brightness for display at index <idx>

use std::env;
use std::thread;
use std::time::Duration;
use twinkle_core::MonitorManager;

fn main() {
    let args: Vec<String> = env::args().collect();
    let manager = MonitorManager::new(50);

    println!("Scanning Windows displays (WMI + DDC/CI)...");
    let monitors = manager.refresh();

    if monitors.is_empty() {
        println!("No controllable WMI or DDC/CI displays found.");
        return;
    }

    for (idx, m) in monitors.iter().enumerate() {
        println!(
            "[{idx}] {} | backend={:?} | brightness={}% (max={}) | primary={} | id={}",
            m.name, m.backend, m.brightness, m.max_brightness, m.is_primary, m.id
        );
        if m.contrast.is_some() || m.volume.is_some() || m.input_source.is_some() {
            println!(
                "    contrast={:?} volume={:?} input=0x{:02X}",
                m.contrast,
                m.volume,
                m.input_source.unwrap_or(0)
            );
        }
    }

    if args.len() == 4 && args[1] == "set" {
        if let (Ok(idx), Ok(val)) = (args[2].parse::<usize>(), args[3].parse::<u32>()) {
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
