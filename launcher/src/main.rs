//! ThinBook launcher: the only app on the ThinBook Air. It shows your remote workspaces,
//! starts the right remote desktop client for each one, and holds the local settings.

mod config;
mod editor;
mod session;
mod settings;
mod sys;
mod window;

use adw::prelude::*;
use gtk::{gdk, glib};

const APP_ID: &str = "dev.thinbook.Launcher";

const CSS: &str = r#"
.brand { font-weight: 800; font-size: 15pt; letter-spacing: 0.5px; }
.brand-logo { color: @accent_color; -gtk-icon-size: 20px; }
.clock { font-size: 64pt; font-weight: 200; letter-spacing: -2px; }
.date { font-size: 15pt; opacity: 0.65; margin-top: -6px; }
.section-title { font-size: 13pt; font-weight: 700; opacity: 0.8; }

.ws-card {
  padding: 22px;
  min-height: 170px;
  border-radius: 18px;
  transition: background 120ms ease;
}
.ws-card:hover { background-color: alpha(@card_fg_color, 0.04); }
.card-title { font-size: 14pt; font-weight: 700; }
.card-subtitle { opacity: 0.6; }
.card-status { font-size: 10pt; opacity: 0.75; }
.card-edit { opacity: 0.55; }
.card-edit:hover { opacity: 1; }
.badge {
  font-size: 9pt; font-weight: 700; padding: 2px 9px; border-radius: 99px;
  background: alpha(@accent_bg_color, 0.15); color: @accent_color;
}
.add-card { border: 2px dashed alpha(@card_fg_color, 0.18); background: none; box-shadow: none; }
.add-card label, .add-card image { opacity: 0.7; }

.tile { min-width: 64px; min-height: 64px; border-radius: 16px; color: white; }
.tile-blue   { background: linear-gradient(135deg, #3584e4, #1a5fb4); }
.tile-teal   { background: linear-gradient(135deg, #2ec27e, #1c8f8a); }
.tile-green  { background: linear-gradient(135deg, #57e389, #26a269); }
.tile-yellow { background: linear-gradient(135deg, #f8e45c, #e5a50a); color: #3d3846; }
.tile-orange { background: linear-gradient(135deg, #ffa348, #e66100); }
.tile-red    { background: linear-gradient(135deg, #f66151, #c01c28); }
.tile-purple { background: linear-gradient(135deg, #c061cb, #813d9c); }
.tile-slate  { background: linear-gradient(135deg, #77767b, #3d3846); }

.status-dot { font-size: 9pt; }
.status-dot.online { color: #2ec27e; }
.status-dot.connected { color: @accent_color; }
.status-dot.offline { color: #e01b24; }
.status-dot.unknown { color: alpha(@window_fg_color, 0.35); }

.session-pill {
  border-radius: 99px; padding: 2px 4px 2px 8px;
  background: alpha(@accent_bg_color, 0.12);
}
.statusbar { padding: 8px 18px; font-size: 10.5pt; }
"#;

fn seed_demo() {
    use config::{Protocol, Workspace};
    let d = |name: &str, icon: &str, color: &str, p: Protocol, host: &str, user: &str| Workspace {
        name: name.into(),
        icon: icon.into(),
        color: color.into(),
        protocol: p,
        host: host.into(),
        username: user.into(),
        ..Default::default()
    };
    let mut list = vec![
        d("Work PC", "work", "blue", Protocol::Rdp, "workpc.tail-net.ts.net", "alex"),
        d("Contabo Windows", "cloud", "purple", Protocol::Rdp, "10.8.0.10", "Administrator"),
        d("Linux Dev Box", "server", "orange", Protocol::Rdp, "10.8.0.20", "dev"),
        d("Mac mini", "desktop", "slate", Protocol::Rustdesk, "123 456 789", ""),
        d("Gaming PC", "game", "red", Protocol::Moonlight, "gaming-pc.local", ""),
        d("VPS Shell", "terminal", "teal", Protocol::Ssh, "vps.example.com", "root"),
    ];
    list[0].autoconnect = true;
    for (i, w) in list.iter_mut().enumerate() {
        w.id = format!("demo{i}");
    }
    let _ = config::save_workspaces(&list);
}

fn main() -> glib::ExitCode {
    if sys::demo_mode() && config::load_workspaces().is_empty() {
        seed_demo();
    }
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_startup(|_| {
        let provider = gtk::CssProvider::new();
        provider.load_from_string(CSS);
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    app.connect_activate(|app| {
        // Single instance: re-activating just brings the window back.
        if let Some(w) = app.active_window() {
            w.present();
            return;
        }
        settings::apply(&config::load_settings());
        let state = window::build(app);
        state.window.present();
        // Used only for documentation screenshots.
        match std::env::var("THINBOOK_SCREEN").as_deref() {
            Ok("settings") => settings::open(&state),
            Ok("editor") => {
                let first = state.workspaces.borrow().first().cloned();
                editor::open(&state, first);
            }
            Ok("new") => editor::open(&state, None),
            _ => {}
        }
        // Keep a reference alive for the lifetime of the app.
        std::mem::forget(state);
    });
    app.run()
}
