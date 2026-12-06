//! Workspace profiles, stored secrets and local device preferences.
//!
//! * Profiles:   ~/.config/thinbook/workspaces.toml
//! * Secrets:    ~/.local/share/thinbook/secrets.toml (mode 0600; the disk itself is LUKS-encrypted)
//! * Settings:   ~/.config/thinbook/settings.toml

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    #[default]
    Rdp,
    Vnc,
    Rustdesk,
    Moonlight,
    Ssh,
}

impl Protocol {
    pub const ALL: [Protocol; 5] = [
        Protocol::Rdp,
        Protocol::Vnc,
        Protocol::Rustdesk,
        Protocol::Moonlight,
        Protocol::Ssh,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Protocol::Rdp => "RDP",
            Protocol::Vnc => "VNC",
            Protocol::Rustdesk => "RustDesk",
            Protocol::Moonlight => "Moonlight",
            Protocol::Ssh => "SSH",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Protocol::Rdp => "Windows, Linux (xrdp / GNOME) — best all-rounder",
            Protocol::Vnc => "macOS Screen Sharing, Linux — simple fallback",
            Protocol::Rustdesk => "Macs and machines behind NAT",
            Protocol::Moonlight => "PCs with a GPU running Sunshine — lowest latency",
            Protocol::Ssh => "Terminal on a server",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Protocol::Rdp => 3389,
            Protocol::Vnc => 5900,
            Protocol::Rustdesk => 21118,
            Protocol::Moonlight => 47989,
            Protocol::Ssh => 22,
        }
    }

    pub fn index(self) -> u32 {
        Protocol::ALL.iter().position(|p| *p == self).unwrap_or(0) as u32
    }
}

/// Tile icon choices: (key, symbolic icon name, label).
pub const ICONS: [(&str, &str, &str); 8] = [
    ("desktop", "computer-symbolic", "Desktop"),
    ("server", "network-server-symbolic", "Server"),
    ("laptop", "computer-laptop-symbolic", "Laptop"),
    ("cloud", "weather-overcast-symbolic", "Cloud"),
    ("terminal", "utilities-terminal-symbolic", "Terminal"),
    ("work", "x-office-document-symbolic", "Work"),
    ("game", "input-gaming-symbolic", "Gaming"),
    ("media", "video-display-symbolic", "Display"),
];

/// Tile colour choices: (key, label).
pub const COLORS: [(&str, &str); 8] = [
    ("blue", "Blue"),
    ("teal", "Teal"),
    ("green", "Green"),
    ("yellow", "Yellow"),
    ("orange", "Orange"),
    ("red", "Red"),
    ("purple", "Purple"),
    ("slate", "Slate"),
];

pub fn icon_name(key: &str) -> &'static str {
    ICONS
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, n, _)| *n)
        .unwrap_or("computer-symbolic")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub color: String,
    pub protocol: Protocol,
    /// Hostname / IP (or RustDesk ID).
    pub host: String,
    /// 0 = protocol default.
    pub port: u16,
    pub username: String,
    pub domain: String,
    /// Connect automatically when the laptop starts.
    pub autoconnect: bool,
    /// Remote desktop scale in percent (RDP): 100, 140 or 180 / 200.
    pub scale: u32,
    pub audio: bool,
    pub microphone: bool,
    pub clipboard: bool,
    /// Share ~/Shared with the remote computer (RDP drive redirection).
    pub share_files: bool,
    pub multimon: bool,
    /// Keep the shell alive on the server between connections (SSH via tmux).
    pub persistent: bool,
    /// Moonlight app name (default "Desktop").
    pub app: String,
    /// Extra command-line arguments for the client, for power users.
    pub extra_args: String,
}

impl Default for Workspace {
    fn default() -> Self {
        Workspace {
            id: new_id(),
            name: String::new(),
            icon: "desktop".into(),
            color: "blue".into(),
            protocol: Protocol::Rdp,
            host: String::new(),
            port: 0,
            username: String::new(),
            domain: String::new(),
            autoconnect: false,
            scale: 200,
            audio: true,
            microphone: true,
            clipboard: true,
            share_files: false,
            multimon: false,
            persistent: true,
            app: "Desktop".into(),
            extra_args: String::new(),
        }
    }
}

impl Workspace {
    pub fn port_or_default(&self) -> u16 {
        if self.port == 0 {
            self.protocol.default_port()
        } else {
            self.port
        }
    }

    pub fn subtitle(&self) -> String {
        if self.host.is_empty() {
            self.protocol.label().to_string()
        } else {
            format!("{} · {}", self.protocol.label(), self.host)
        }
    }
}

fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("ws{:x}", n)
}

#[derive(Serialize, Deserialize, Default)]
struct WorkspaceFile {
    #[serde(default)]
    workspace: Vec<Workspace>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// "suspend" | "hibernate" | "poweroff" | "nothing"
    pub lid_action: String,
    /// Lock the screen after this many idle minutes (0 = never).
    pub lock_minutes: u32,
    /// Make the ⌘ key act as Ctrl (handy for Windows/Linux hosts).
    pub cmd_as_ctrl: bool,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub pointer_speed: f64,
    pub display_scale: f64,
    /// "system" (automatic: dark at night) | "light" | "dark"
    pub theme: String,
    /// "color:<key>" | "image:<key>" | "pride:<key>"
    pub palette: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lid_action: "poweroff".into(),
            lock_minutes: 10,
            cmd_as_ctrl: true,
            natural_scroll: true,
            tap_to_click: true,
            pointer_speed: 0.2,
            display_scale: 2.0,
            theme: "system".into(),
            palette: "color:blue".into(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("THINBOOK_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    gtk::glib::user_config_dir().join("thinbook")
}

fn data_dir() -> PathBuf {
    if let Ok(d) = std::env::var("THINBOOK_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    gtk::glib::user_data_dir().join("thinbook")
}

pub fn shared_dir() -> PathBuf {
    gtk::glib::home_dir().join("Shared")
}

pub fn load_workspaces() -> Vec<Workspace> {
    let path = config_dir().join("workspaces.toml");
    match fs::read_to_string(&path) {
        Ok(s) => match toml::from_str::<WorkspaceFile>(&s) {
            Ok(f) => f.workspace,
            Err(e) => {
                eprintln!("thinbook: cannot parse {}: {e}", path.display());
                Vec::new()
            }
        },
        Err(_) => Vec::new(),
    }
}

pub fn save_workspaces(list: &[Workspace]) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let f = WorkspaceFile {
        workspace: list.to_vec(),
    };
    let text = toml::to_string_pretty(&f).map_err(std::io::Error::other)?;
    atomic_write(&dir.join("workspaces.toml"), text.as_bytes(), 0o644)
}

pub fn load_settings() -> Settings {
    fs::read_to_string(config_dir().join("settings.toml"))
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(s: &Settings) -> std::io::Result<()> {
    let dir = config_dir();
    fs::create_dir_all(&dir)?;
    let text = toml::to_string_pretty(s).map_err(std::io::Error::other)?;
    atomic_write(&dir.join("settings.toml"), text.as_bytes(), 0o644)
}

fn secrets_path() -> PathBuf {
    data_dir().join("secrets.toml")
}

fn load_secrets() -> BTreeMap<String, String> {
    fs::read_to_string(secrets_path())
        .ok()
        .and_then(|s| toml::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn get_secret(id: &str) -> Option<String> {
    load_secrets().remove(id).filter(|s| !s.is_empty())
}

pub fn set_secret(id: &str, secret: Option<&str>) -> std::io::Result<()> {
    let mut all = load_secrets();
    match secret {
        Some(s) if !s.is_empty() => {
            all.insert(id.to_string(), s.to_string());
        }
        _ => {
            all.remove(id);
        }
    }
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    let text = toml::to_string(&all).map_err(std::io::Error::other)?;
    atomic_write(&secrets_path(), text.as_bytes(), 0o600)
}

fn atomic_write(path: &std::path::Path, data: &[u8], mode: u32) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(mode)
            .open(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}
