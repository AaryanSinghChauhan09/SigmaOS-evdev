#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-input — input device CLI.
//!
//! Usage:
//!   sigmaos-input list           # all input devices
//!   sigmaos-input devices        # same as list
//!   sigmaos-input kinds          # kind histogram
//!   sigmaos-input unbound        # devices without event nodes
//!   sigmaos-input <kind>         # filter by kind (mouse/keyboard/...)

use evdev as lib;
use std::collections::BTreeMap;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("list");
    let devs = lib::live_devices();
    match cmd {
        "list" | "devices" => {
            for d in &devs {
                let kinds = lib::supported_types(d).join(",");
                println!(
                    "{:<28} {:<12} {} [{}]",
                    d.name,
                    lib::classify(d),
                    d.event_nodes.join(" "),
                    kinds
                );
            }
            println!("# {} device(s)", devs.len());
            ExitCode::SUCCESS
        }
        "kinds" => {
            let mut hist: BTreeMap<&str, usize> = BTreeMap::new();
            for d in &devs {
                *hist.entry(lib::classify(d)).or_default() += 1;
            }
            for (k, n) in hist {
                println!("{k}: {n}");
            }
            ExitCode::SUCCESS
        }
        "unbound" => {
            for d in devs.iter().filter(|d| lib::unbound(d)) {
                println!("{} ({})", d.name, d.phys);
            }
            ExitCode::SUCCESS
        }
        _ => {
            let filtered: Vec<_> = devs.iter().filter(|d| lib::classify(d) == cmd).collect();
            if filtered.is_empty() && cmd != "list" && cmd != "devices" {
                eprintln!("usage: sigmaos-input <list|devices|kinds|unbound|mouse|keyboard|touchpad|gamepad|joystick|tablet>");
                return ExitCode::from(2);
            }
            for d in filtered {
                println!("{} {}", d.name, d.event_nodes.join(" "));
            }
            ExitCode::SUCCESS
        }
    }
}
