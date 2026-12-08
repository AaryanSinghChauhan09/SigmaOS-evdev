#![forbid(unsafe_code)]
//! SigmaOS-evdev — input device inventory.
//!
//! Parses /proc/bus/input/devices for handlers (eventN, mouseN,
//! jsN), capabilities bitmaps (EV_KEY/EV_REL/EV_ABS), and key maps;
//! cross-references /sys/class/input for physical device info.

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct InputDevice {
    pub name: String,
    pub phys: String,
    pub uniq: String,
    pub handlers: Vec<String>,    // event0, mouse0, js0
    pub event_nodes: Vec<String>, // just the eventN subset
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    pub bustype: Option<String>,
    pub capabilities: BTreeMap<String, u64>, // EV_KEY, EV_REL, EV_ABS...
}

/// Parse /proc/bus/input/devices text into devices.
pub fn parse_devices(text: &str) -> Vec<InputDevice> {
    let mut out = Vec::new();
    let mut cur: Option<InputDevice> = None;
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.is_empty() {
            if let Some(d) = cur.take() {
                out.push(d);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("I: ") {
            // Bus=XXXX Vendor=XXXX Product=XXXX Version=XXXX
            let mut d = InputDevice {
                name: String::new(),
                phys: String::new(),
                uniq: String::new(),
                handlers: Vec::new(),
                event_nodes: Vec::new(),
                vendor: None,
                product: None,
                version: None,
                bustype: None,
                capabilities: BTreeMap::new(),
            };
            for tok in rest.split_whitespace() {
                if let Some((k, v)) = tok.split_once('=') {
                    match k {
                        "Bus" => d.bustype = Some(v.to_string()),
                        "Vendor" => d.vendor = Some(v.to_string()),
                        "Product" => d.product = Some(v.to_string()),
                        "Version" => d.version = Some(v.to_string()),
                        _ => {}
                    }
                }
            }
            cur = Some(d);
            continue;
        }
        let Some(d) = cur.as_mut() else { continue };
        if let Some(v) = line.strip_prefix("N: Name=\"") {
            d.name = v.trim_end_matches('"').to_string();
        } else if let Some(v) = line.strip_prefix("P: Phys=") {
            d.phys = v.to_string();
        } else if line.starts_with("S: Sysfs=") {
            // sysfs path — could resolve device info; skip for now
        } else if let Some(v) = line.strip_prefix("U: Uniq=") {
            d.uniq = v.to_string();
        } else if let Some(v) = line.strip_prefix("H: Handlers=") {
            d.handlers = v.split_whitespace().map(str::to_string).collect();
            d.event_nodes = d
                .handlers
                .iter()
                .filter(|h| h.starts_with("event"))
                .cloned()
                .collect();
        } else if let Some(rest) = line.strip_prefix("B: ") {
            // capability lines: "B: KEY=...", "B: REL=..." — value is hex bitmap
            if let Some((k, v)) = rest.split_once('=') {
                if let Ok(bitmap) =
                    u64::from_str_radix(v.split_whitespace().next().unwrap_or("0"), 16)
                {
                    d.capabilities.insert(k.trim().to_string(), bitmap);
                }
            }
        }
    }
    if let Some(d) = cur.take() {
        out.push(d);
    }
    out
}

/// Load live devices.
pub fn live_devices() -> Vec<InputDevice> {
    std::fs::read_to_string("/proc/bus/input/devices")
        .map(|t| parse_devices(&t))
        .unwrap_or_default()
}

/// Capability bit helpers (linux/input-event-codes.h).pub const EV_SYN: u64 = 0x00;
pub const EV_KEY: u64 = 0x01;
pub const EV_REL: u64 = 0x02;
pub const EV_ABS: u64 = 0x03;
pub const EV_MSC: u64 = 0x04;
pub const EV_SW: u64 = 0x05;
pub const EV_LED: u64 = 0x11;
pub const EV_SND: u64 = 0x12;
pub const EV_REP: u64 = 0x14;
pub const EV_FF: u64 = 0x15;

/// Event-type names.
pub fn event_type_name(code: u64) -> Option<&'static str> {
    Some(match code {
        0x00 => "EV_SYN",
        0x01 => "EV_KEY",
        0x02 => "EV_REL",
        0x03 => "EV_ABS",
        0x04 => "EV_MSC",
        0x05 => "EV_SW",
        0x06 => "EV_LED",
        0x07 => "EV_SND",
        0x08 => "EV_REP",
        0x09 => "EV_FF",
        0x0a => "EV_PWR",
        0x0b => "EV_FF_STATUS",
        _ => return None,
    })
}

/// Which event types a device supports (KEY/REL/ABS presence).
pub fn supported_types(d: &InputDevice) -> Vec<&'static str> {
    // capability lines are keyed "KEY"/"REL"/"ABS" in our parse
    let mut out = Vec::new();
    if d.capabilities.contains_key("KEY") {
        out.push("keys");
    }
    if d.capabilities.contains_key("REL") {
        out.push("relative");
    }
    if d.capabilities.contains_key("ABS") {
        out.push("absolute");
    }
    if d.capabilities.contains_key("MSC") {
        out.push("misc");
    }
    if d.capabilities.contains_key("SW") {
        out.push("switch");
    }
    if d.capabilities.contains_key("LED") {
        out.push("leds");
    }
    if d.capabilities.contains_key("SND") {
        out.push("sounds");
    }
    if d.capabilities.contains_key("FF") {
        out.push("force-feedback");
    }
    out
}

/// Classify device kind heuristically.
pub fn classify(d: &InputDevice) -> &'static str {
    let name = d.name.to_lowercase();
    if name.contains("mouse") || name.contains("trackpoint") {
        return "mouse";
    }
    if name.contains("keyboard") || name.contains("kbd") {
        return "keyboard";
    }
    if name.contains("touchpad") || name.contains("touch") && name.contains("pad") {
        return "touchpad";
    }
    if name.contains("gamepad")
        || name.contains("joystick")
        || name.contains("x-box")
        || name.contains("dualshock")
    {
        return "gamepad";
    }
    if name.contains("tablet") {
        return "tablet";
    }
    if d.handlers.iter().any(|h| h.starts_with("js")) {
        return "joystick";
    }
    if d.capabilities.contains_key("ABS") && !d.capabilities.contains_key("REL") {
        return "absolute-pointer";
    }
    "input"
}

/// Devices with no event node (unbound handler).
pub fn unbound(d: &InputDevice) -> bool {
    d.event_nodes.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_proc_input() {
        let t = r#"I: Bus=0011 Vendor=0001 Product=0001 Version=ab83
N: Name="Virtual core XTEST keyboard"
P: Phys=fnfix/event1
S: Sysfs=/devices/virtual/input/input1
U: Uniq=
H: Handlers=kbd event1 
B: KEY=20000000000 0 0 0
B: EV=120013

I: Bus=0003 Vendor=093a Product=2510 Version=0111
N: Name="Pixart Optical Mouse"
P: Phys=usb-0000:00:14.0-2/input0
H: Handlers=mouse0 event3 
B: EV=17
B: KEY=ff0000 0 0 0 0
B: REL=103
"#;
        let devs = parse_devices(t);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].name, "Virtual core XTEST keyboard");
        assert_eq!(devs[0].event_nodes, vec!["event1"]);
        assert_eq!(devs[0].vendor.as_deref(), Some("0001"));
        assert_eq!(devs[1].handlers.len(), 2);
        assert!(devs[1].capabilities.contains_key("REL"));
        assert_eq!(classify(&devs[1]), "mouse");
    }

    #[test]
    fn unbound_detected() {
        let d = InputDevice {
            name: "x".into(),
            phys: String::new(),
            uniq: String::new(),
            handlers: vec![],
            event_nodes: vec![],
            vendor: None,
            product: None,
            version: None,
            bustype: None,
            capabilities: BTreeMap::new(),
        };
        assert!(unbound(&d));
    }

    #[test]
    fn live_scan() {
        let devs = live_devices();
        // ensure no panic; count may be >0 on real systems
        let _ = devs.len();
    }
}
