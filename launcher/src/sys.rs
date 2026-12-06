//! Thin wrappers around the system tools the launcher drives.
//! Everything here is called on demand (never polled in a tight loop) to keep idle CPU near zero.

use std::fs;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Run a command and return stdout (trimmed) on success.
pub fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if err.is_empty() {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        } else {
            err
        };
        Err(if msg.is_empty() {
            format!("{cmd} failed")
        } else {
            msg
        })
    }
}

/// Fire-and-forget.
pub fn spawn(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn is_live_system() -> bool {
    Path::new("/etc/thinbook-live").exists()
}

pub fn demo_mode() -> bool {
    std::env::var("THINBOOK_DEMO").is_ok()
}

// ---------------------------------------------------------------- sway

pub fn sway(cmd: &str) {
    spawn("swaymsg", &[cmd]);
}

pub const HOME_WS: u32 = 1;
pub const TERMINAL_WS: u32 = 2;

pub fn go_workspace(n: u32) {
    sway(&format!("workspace number {n}"));
}

/// Open the local terminal (foot) on its own workspace.
pub fn open_terminal(command: Option<&str>) {
    go_workspace(TERMINAL_WS);
    let mut args: Vec<String> = vec![
        "--app-id=thinbook-terminal".into(),
        "--title=Terminal".into(),
    ];
    if let Some(c) = command {
        args.push("sh".into());
        args.push("-c".into());
        args.push(format!(
            "{c}; echo; echo 'Press Enter to close.'; read -r _"
        ));
    }
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    spawn("foot", &refs);
}

// ---------------------------------------------------------------- reachability

pub enum Reach {
    Online(u128),
    Offline(String),
    Unknown,
}

pub fn check_reachable(host: &str, port: u16) -> Reach {
    if host.trim().is_empty() {
        return Reach::Unknown;
    }
    let addrs = match (host.trim(), port).to_socket_addrs() {
        Ok(a) => a.collect::<Vec<_>>(),
        Err(_) => return Reach::Offline("Name not found".into()),
    };
    let start = std::time::Instant::now();
    for a in addrs {
        if TcpStream::connect_timeout(&a, Duration::from_millis(1500)).is_ok() {
            return Reach::Online(start.elapsed().as_millis());
        }
    }
    Reach::Offline("Not reachable".into())
}

// ---------------------------------------------------------------- power

#[derive(Default, Clone)]
pub struct Battery {
    pub present: bool,
    pub percent: u32,
    pub status: String,
    pub health: Option<u32>,
    pub cycles: Option<u32>,
    pub watts: Option<f64>,
}

fn read_trim(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

fn read_num(p: &Path) -> Option<f64> {
    read_trim(p)?.parse().ok()
}

pub fn battery() -> Battery {
    if demo_mode() {
        return Battery {
            present: true,
            percent: 86,
            status: "Discharging".into(),
            health: Some(91),
            cycles: Some(212),
            watts: Some(3.4),
        };
    }
    let Ok(dir) = fs::read_dir("/sys/class/power_supply") else {
        return Battery::default();
    };
    for e in dir.flatten() {
        let p = e.path();
        if read_trim(&p.join("type")).as_deref() != Some("Battery") {
            continue;
        }
        let full = read_num(&p.join("energy_full")).or_else(|| read_num(&p.join("charge_full")));
        let design = read_num(&p.join("energy_full_design"))
            .or_else(|| read_num(&p.join("charge_full_design")));
        let watts = read_num(&p.join("power_now"))
            .map(|uw| uw / 1_000_000.0)
            .or_else(|| {
                let v = read_num(&p.join("voltage_now"))?;
                let a = read_num(&p.join("current_now"))?;
                Some(v * a / 1e12)
            });
        return Battery {
            present: true,
            percent: read_num(&p.join("capacity")).unwrap_or(0.0) as u32,
            status: read_trim(&p.join("status")).unwrap_or_default(),
            health: match (full, design) {
                (Some(f), Some(d)) if d > 0.0 => Some((f / d * 100.0).round() as u32),
                _ => None,
            },
            cycles: read_num(&p.join("cycle_count")).map(|c| c as u32),
            watts,
        };
    }
    Battery::default()
}

pub fn battery_icon(b: &Battery) -> &'static str {
    if !b.present {
        return "ac-adapter-symbolic";
    }
    let charging = b.status == "Charging" || b.status == "Full";
    let level = match b.percent {
        0..=10 => "empty",
        11..=35 => "caution",
        36..=70 => "low",
        71..=95 => "good",
        _ => "full",
    };
    match (level, charging) {
        ("empty", false) => "battery-empty-symbolic",
        ("empty", true) => "battery-empty-charging-symbolic",
        ("caution", false) => "battery-caution-symbolic",
        ("caution", true) => "battery-caution-charging-symbolic",
        ("low", false) => "battery-low-symbolic",
        ("low", true) => "battery-low-charging-symbolic",
        ("good", false) => "battery-good-symbolic",
        ("good", true) => "battery-good-charging-symbolic",
        (_, false) => "battery-full-symbolic",
        (_, true) => "battery-full-charging-symbolic",
    }
}

// ---------------------------------------------------------------- network (NetworkManager)

#[derive(Clone, Debug)]
pub struct WifiNetwork {
    pub in_use: bool,
    pub ssid: String,
    pub signal: u32,
    pub secure: bool,
}

/// Currently active Wi-Fi SSID, or "Ethernet", or None.
pub fn network_summary() -> Option<String> {
    if demo_mode() {
        return Some("Home Wi-Fi".into());
    }
    let out = run("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "device"]).ok()?;
    let mut eth = None;
    for line in out.lines() {
        let f = split_nmcli(line);
        if f.len() < 3 || f[1] != "connected" {
            continue;
        }
        match f[0].as_str() {
            "wifi" => return Some(f[2].clone()),
            "ethernet" => eth = Some("Ethernet".to_string()),
            _ => {}
        }
    }
    eth
}

pub fn wifi_enabled() -> bool {
    run("nmcli", &["radio", "wifi"])
        .map(|s| s == "enabled")
        .unwrap_or(demo_mode())
}

pub fn wifi_list(rescan: bool) -> Vec<WifiNetwork> {
    if demo_mode() {
        return vec![
            WifiNetwork { in_use: true, ssid: "Home Wi-Fi".into(), signal: 82, secure: true },
            WifiNetwork { in_use: false, ssid: "Office 5G".into(), signal: 64, secure: true },
            WifiNetwork { in_use: false, ssid: "Café Guest".into(), signal: 41, secure: false },
        ];
    }
    let mut args = vec!["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list"];
    if rescan {
        args.extend(["--rescan", "yes"]);
    }
    let Ok(out) = run("nmcli", &args) else {
        return Vec::new();
    };
    let mut list: Vec<WifiNetwork> = Vec::new();
    for line in out.lines() {
        let f = split_nmcli(line);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let n = WifiNetwork {
            in_use: f[0] == "*",
            ssid: f[1].clone(),
            signal: f[2].parse().unwrap_or(0),
            secure: !f[3].is_empty() && f[3] != "--",
        };
        match list.iter_mut().find(|x| x.ssid == n.ssid) {
            Some(x) => {
                x.in_use |= n.in_use;
                x.signal = x.signal.max(n.signal);
            }
            None => list.push(n),
        }
    }
    list.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    list
}

#[derive(Clone, Debug)]
pub struct VpnConn {
    pub name: String,
    pub kind: String,
    pub active: bool,
}

pub fn vpn_list() -> Vec<VpnConn> {
    if demo_mode() {
        return vec![
            VpnConn { name: "contabo-hub".into(), kind: "WireGuard".into(), active: true },
            VpnConn { name: "office".into(), kind: "WireGuard".into(), active: false },
        ];
    }
    let Ok(out) = run("nmcli", &["-t", "-f", "NAME,TYPE,ACTIVE", "connection", "show"]) else {
        return Vec::new();
    };
    out.lines()
        .filter_map(|l| {
            let f = split_nmcli(l);
            if f.len() < 3 {
                return None;
            }
            let kind = match f[1].as_str() {
                "wireguard" => "WireGuard",
                "vpn" => "VPN",
                _ => return None,
            };
            Some(VpnConn {
                name: f[0].clone(),
                kind: kind.into(),
                active: f[2] == "yes",
            })
        })
        .collect()
}

pub fn tailscale_status() -> Option<bool> {
    if demo_mode() {
        return None;
    }
    let out = Command::new("tailscale").arg("status").output().ok()?;
    Some(out.status.success())
}

/// nmcli terse output escapes ':' as '\:'.
fn split_nmcli(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut esc = false;
    for c in line.chars() {
        if esc {
            fields.last_mut().unwrap().push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == ':' {
            fields.push(String::new());
        } else {
            fields.last_mut().unwrap().push(c);
        }
    }
    fields
}

// ---------------------------------------------------------------- bluetooth (BlueZ)

#[derive(Clone, Debug)]
pub struct BtDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub paired: bool,
    pub battery: Option<u32>,
    pub icon: String,
}

pub fn bt_powered() -> bool {
    if demo_mode() {
        return true;
    }
    run("bluetoothctl", &["show"])
        .map(|s| s.contains("Powered: yes"))
        .unwrap_or(false)
}

pub fn bt_devices() -> Vec<BtDevice> {
    if demo_mode() {
        return vec![
            BtDevice { mac: "00:00:00:00:00:01".into(), name: "AirPods Pro".into(), connected: true, paired: true, battery: Some(85), icon: "audio-headphones".into() },
            BtDevice { mac: "00:00:00:00:00:02".into(), name: "MX Master 3S".into(), connected: false, paired: true, battery: None, icon: "input-mouse".into() },
            BtDevice { mac: "00:00:00:00:00:03".into(), name: "Magic Keyboard".into(), connected: false, paired: false, battery: None, icon: "input-keyboard".into() },
        ];
    }
    let Ok(out) = run("bluetoothctl", &["devices"]) else {
        return Vec::new();
    };
    let paired = run("bluetoothctl", &["devices", "Paired"]).unwrap_or_default();
    let connected = run("bluetoothctl", &["devices", "Connected"]).unwrap_or_default();
    out.lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, ' ');
            if it.next()? != "Device" {
                return None;
            }
            let mac = it.next()?.to_string();
            let name = it.next().unwrap_or("").to_string();
            let info = run("bluetoothctl", &["info", &mac]).unwrap_or_default();
            // "Battery Percentage: 0x55 (85)"
            let battery = info
                .lines()
                .find(|l| l.trim_start().starts_with("Battery Percentage"))
                .and_then(|l| l.rsplit('(').next())
                .and_then(|v| v.trim_end_matches(')').trim().parse().ok());
            let icon = info
                .lines()
                .find_map(|l| l.trim_start().strip_prefix("Icon: "))
                .unwrap_or("bluetooth")
                .to_string();
            Some(BtDevice {
                connected: connected.contains(&mac),
                paired: paired.contains(&mac),
                mac,
                name,
                battery,
                icon,
            })
        })
        .collect()
}

// ---------------------------------------------------------------- display

pub fn brightness() -> Option<(f64, f64)> {
    if demo_mode() {
        return Some((60.0, 100.0));
    }
    let cur: f64 = run("brightnessctl", &["get"]).ok()?.parse().ok()?;
    let max: f64 = run("brightnessctl", &["max"]).ok()?.parse().ok()?;
    Some((cur, max))
}

pub fn set_brightness_percent(p: f64) {
    spawn("brightnessctl", &["-q", "set", &format!("{}%", p.clamp(1.0, 100.0).round())]);
}

#[derive(Clone, Debug)]
pub struct Output {
    pub name: String,
    pub description: String,
    pub active: bool,
    pub scale: f64,
    pub mode: String,
}

pub fn outputs() -> Vec<Output> {
    if demo_mode() {
        return vec![
            Output { name: "eDP-1".into(), description: "Built-in Retina display".into(), active: true, scale: 2.0, mode: "2560×1600".into() },
            Output { name: "DP-1".into(), description: "Dell U2723QE".into(), active: true, scale: 1.5, mode: "3840×2160".into() },
        ];
    }
    let Ok(out) = run("swaymsg", &["-t", "get_outputs", "-r"]) else {
        return Vec::new();
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&out) else {
        return Vec::new();
    };
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|o| {
                    let name = o["name"].as_str().unwrap_or("").to_string();
                    let desc = if name.starts_with("eDP") {
                        "Built-in Retina display".to_string()
                    } else {
                        format!(
                            "{} {}",
                            o["make"].as_str().unwrap_or(""),
                            o["model"].as_str().unwrap_or("")
                        )
                        .trim()
                        .to_string()
                    };
                    let m = &o["current_mode"];
                    Output {
                        description: desc,
                        active: o["active"].as_bool().unwrap_or(false),
                        scale: o["scale"].as_f64().unwrap_or(1.0),
                        mode: match (m["width"].as_i64(), m["height"].as_i64()) {
                            (Some(w), Some(h)) => format!("{w}×{h}"),
                            _ => String::new(),
                        },
                        name,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------- audio (PipeWire via wpctl)

pub fn volume(target: &str) -> Option<(f64, bool)> {
    if demo_mode() {
        return Some((if target.contains("SINK") { 0.55 } else { 0.8 }, false));
    }
    let out = run("wpctl", &["get-volume", target]).ok()?;
    // "Volume: 0.40 [MUTED]"
    let vol = out.split_whitespace().nth(1)?.parse().ok()?;
    Some((vol, out.contains("MUTED")))
}

pub fn set_volume(target: &str, v: f64) {
    spawn("wpctl", &["set-volume", "-l", "1.0", target, &format!("{:.2}", v.clamp(0.0, 1.0))]);
}

pub fn set_mute(target: &str, mute: bool) {
    spawn("wpctl", &["set-mute", target, if mute { "1" } else { "0" }]);
}

#[derive(Clone, Debug)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// Parse the "Sinks:" or "Sources:" block of `wpctl status` (Audio section).
pub fn audio_devices(kind: &str) -> Vec<AudioDevice> {
    if demo_mode() {
        return if kind == "Sinks:" {
            vec![
                AudioDevice { id: "45".into(), name: "MacBook Air Speakers".into(), default: false },
                AudioDevice { id: "61".into(), name: "AirPods Pro".into(), default: true },
            ]
        } else {
            vec![AudioDevice { id: "47".into(), name: "MacBook Air Microphone".into(), default: true }]
        };
    }
    let Ok(out) = run("wpctl", &["status"]) else {
        return Vec::new();
    };
    let mut in_audio = false;
    let mut in_block = false;
    let mut res = Vec::new();
    for line in out.lines() {
        let t = line.trim_start_matches([' ', '│', '├', '└', '─']);
        if line.starts_with("Audio") {
            in_audio = true;
            continue;
        }
        if line.starts_with("Video") || line.starts_with("Settings") {
            in_audio = false;
        }
        if !in_audio {
            continue;
        }
        if t.starts_with(kind) {
            in_block = true;
            continue;
        }
        if in_block {
            if t.is_empty() || t.ends_with(':') {
                in_block = false;
                continue;
            }
            let default = t.starts_with('*');
            let t = t.trim_start_matches('*').trim();
            let Some((id, rest)) = t.split_once('.') else { continue };
            let name = rest.split(" [").next().unwrap_or(rest).trim().to_string();
            res.push(AudioDevice {
                id: id.trim().to_string(),
                name,
                default,
            });
        }
    }
    res
}

// ---------------------------------------------------------------- diagnostics

pub fn cpu_temp() -> Option<f64> {
    if demo_mode() {
        return Some(41.0);
    }
    let dir = fs::read_dir("/sys/class/hwmon").ok()?;
    for e in dir.flatten() {
        if read_trim(&e.path().join("name")).as_deref() == Some("coretemp") {
            return read_num(&e.path().join("temp1_input")).map(|t| t / 1000.0);
        }
    }
    read_num(Path::new("/sys/class/thermal/thermal_zone0/temp")).map(|t| t / 1000.0)
}

pub fn fan_rpm() -> Option<u32> {
    if demo_mode() {
        return Some(0);
    }
    let dir = fs::read_dir("/sys/class/hwmon").ok()?;
    for e in dir.flatten() {
        let p = e.path().join("fan1_input");
        if p.exists() {
            return read_num(&p).map(|r| r as u32);
        }
    }
    None
}

pub fn memory_used_mb() -> Option<(u64, u64)> {
    if demo_mode() {
        return Some((412, 7859));
    }
    let s = fs::read_to_string("/proc/meminfo").ok()?;
    let get = |k: &str| -> Option<u64> {
        s.lines()
            .find(|l| l.starts_with(k))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()
    };
    let total = get("MemTotal:")?;
    let avail = get("MemAvailable:")?;
    Some(((total - avail) / 1024, total / 1024))
}

pub fn uptime() -> String {
    let secs = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;
    if secs >= 3600 {
        format!("{} h {} min", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{} min", secs / 60)
    }
}

pub fn os_version() -> String {
    if demo_mode() {
        return "ThinBook 0.1 (NixOS 26.11)".into();
    }
    read_trim(Path::new("/etc/thinbook-version"))
        .or_else(|| run("nixos-version", &[]).ok().map(|v| format!("NixOS {v}")))
        .unwrap_or_else(|| "development build".into())
}

pub fn ip_addresses() -> String {
    if demo_mode() {
        return "wlan0 192.168.1.42 · wg0 10.8.0.2".into();
    }
    run("ip", &["-br", "-4", "addr"])
        .map(|s| {
            s.lines()
                .filter(|l| !l.starts_with("lo "))
                .filter_map(|l| {
                    let f: Vec<&str> = l.split_whitespace().collect();
                    Some(format!("{} {}", f.first()?, f.get(2)?.split('/').next()?))
                })
                .collect::<Vec<_>>()
                .join(" · ")
        })
        .unwrap_or_default()
}
