//! The local Settings dialog. Only things the laptop itself needs: network, Bluetooth,
//! display, sound, input, power, updates, diagnostics and recovery.

use crate::config::{self, Settings};
use crate::sys;
use crate::window::{self, App};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

/// Apply the saved device preferences to sway (called at startup and after changes).
pub fn apply(s: &Settings) {
    sys::sway(&format!(
        "input type:touchpad natural_scroll {}",
        if s.natural_scroll { "enabled" } else { "disabled" }
    ));
    sys::sway(&format!(
        "input type:touchpad tap {}",
        if s.tap_to_click { "enabled" } else { "disabled" }
    ));
    sys::sway(&format!("input type:touchpad pointer_accel {:.2}", s.pointer_speed));
    sys::sway(&format!(
        "input type:keyboard xkb_options \"{}\"",
        if s.cmd_as_ctrl { "altwin:ctrl_win" } else { "" }
    ));
    sys::sway(&format!("output eDP-1 scale {}", s.display_scale));
    crate::appearance::apply(s);
}

fn save(state: &Rc<App>, s: &Settings) {
    if let Err(e) = config::save_settings(s) {
        state.toast(&format!("Couldn't save settings: {e}"));
    }
    apply(s);
}

pub fn open(state: &Rc<App>) {
    let settings = Rc::new(RefCell::new(config::load_settings()));
    let dialog = adw::PreferencesDialog::builder()
        .title("Settings")
        .content_width(760)
        .content_height(820)
        .build();
    dialog.add(&crate::appearance_page::page(state, &settings));
    dialog.add(&network_page(state, &dialog));
    dialog.add(&bluetooth_page(state));
    dialog.add(&display_page(state, &settings));
    dialog.add(&sound_page());
    dialog.add(&input_page(state, &settings));
    dialog.add(&power_page(state, &settings));
    dialog.add(&system_page(state, &dialog));
    if let Ok(p) = std::env::var("THINBOOK_PAGE") {
        dialog.set_visible_page_name(&p);
    }
    dialog.present(Some(&state.window));
}

fn page(title: &str, icon: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder()
        .title(title)
        .name(title)
        .icon_name(icon)
        .build()
}

fn info_row(title: &str, value: &str) -> adw::ActionRow {
    let r = adw::ActionRow::builder().title(title).build();
    let l = gtk::Label::new(Some(value));
    l.add_css_class("dim-label");
    l.set_selectable(true);
    r.add_suffix(&l);
    r
}

fn button_row_suffix(title: &str, subtitle: &str, label: &str) -> (adw::ActionRow, gtk::Button) {
    let r = adw::ActionRow::builder().title(title).subtitle(subtitle).build();
    let b = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    r.add_suffix(&b);
    (r, b)
}

fn clear_group(group: &adw::PreferencesGroup, rows: &RefCell<Vec<gtk::Widget>>) {
    for r in rows.borrow_mut().drain(..) {
        group.remove(&r);
    }
}

fn run_bg<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    done: impl FnOnce(T) + 'static,
) {
    glib::spawn_future_local(async move {
        if let Ok(v) = gio::spawn_blocking(work).await {
            done(v);
        }
    });
}

// ======================================================================== Network

fn network_page(state: &Rc<App>, dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    let p = page("Network", "network-wireless-symbolic");

    // Wi-Fi
    let g_wifi = adw::PreferencesGroup::builder().title("Wi-Fi").build();
    let wifi_on = adw::SwitchRow::builder()
        .title("Wi-Fi")
        .active(sys::wifi_enabled())
        .build();
    g_wifi.add(&wifi_on);
    let rescan = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .css_classes(["flat"])
        .tooltip_text("Search again")
        .build();
    g_wifi.set_header_suffix(Some(&rescan));
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));

    let fill: Rc<dyn Fn(Vec<sys::WifiNetwork>)> = {
        let g = g_wifi.clone();
        let rows = rows.clone();
        let s = state.clone();
        let d = dialog.clone();
        Rc::new(move |nets: Vec<sys::WifiNetwork>| {
            clear_group(&g, &rows);
            for n in nets.into_iter().take(12) {
                let icon = match n.signal {
                    0..=25 => "network-wireless-signal-weak-symbolic",
                    26..=50 => "network-wireless-signal-ok-symbolic",
                    51..=75 => "network-wireless-signal-good-symbolic",
                    _ => "network-wireless-signal-excellent-symbolic",
                };
                let row = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(&n.ssid))
                    .subtitle(if n.in_use {
                        "Connected"
                    } else if n.secure {
                        "Secured"
                    } else {
                        "Open"
                    })
                    .activatable(!n.in_use)
                    .build();
                row.add_prefix(&gtk::Image::from_icon_name(icon));
                if n.in_use {
                    row.add_suffix(&gtk::Image::from_icon_name("object-select-symbolic"));
                } else if n.secure {
                    row.add_suffix(&gtk::Image::from_icon_name("system-lock-screen-symbolic"));
                }
                let s2 = s.clone();
                let d2 = d.clone();
                row.connect_activated(move |_| wifi_connect(&s2, &d2, &n));
                g.add(&row);
                rows.borrow_mut().push(row.upcast());
            }
        })
    };
    fill(sys::wifi_list(false));
    {
        let fill = fill.clone();
        rescan.connect_clicked(move |b| {
            b.set_sensitive(false);
            let b = b.clone();
            let fill = fill.clone();
            run_bg(
                || sys::wifi_list(true),
                move |n| {
                    fill(n);
                    b.set_sensitive(true);
                },
            );
        });
    }
    wifi_on.connect_active_notify(|r| {
        sys::spawn("nmcli", &["radio", "wifi", if r.is_active() { "on" } else { "off" }]);
    });
    p.add(&g_wifi);

    // VPN
    let g_vpn = adw::PreferencesGroup::builder()
        .title("VPN")
        .description("Keep remote desktops off the public internet: connect through WireGuard or Tailscale.")
        .build();
    for v in sys::vpn_list() {
        let r = adw::SwitchRow::builder()
            .title(glib::markup_escape_text(&v.name))
            .subtitle(&v.kind)
            .active(v.active)
            .build();
        let s = state.clone();
        let name = v.name.clone();
        r.connect_active_notify(move |r| {
            let up = r.is_active();
            let name = name.clone();
            let s = s.clone();
            run_bg(
                move || sys::run("nmcli", &["connection", if up { "up" } else { "down" }, &name]),
                move |res| {
                    if let Err(e) = res {
                        s.toast(&e);
                    }
                    window::refresh_status(&s);
                },
            );
        });
        g_vpn.add(&r);
    }
    if let Some(up) = sys::tailscale_status() {
        let r = adw::SwitchRow::builder()
            .title("Tailscale")
            .subtitle("Mesh VPN — sign in once from the Terminal with: tailscale up")
            .active(up)
            .build();
        r.connect_active_notify(|r| {
            sys::spawn("tailscale", &[if r.is_active() { "up" } else { "down" }]);
        });
        g_vpn.add(&r);
    }
    let (imp, imp_btn) = button_row_suffix(
        "Add WireGuard connection",
        "Import a .conf file from your VPN server",
        "Import…",
    );
    {
        let s = state.clone();
        imp_btn.connect_clicked(move |_| {
            let fd = gtk::FileDialog::builder().title("Choose a WireGuard .conf file").build();
            let s = s.clone();
            fd.open(Some(&s.window.clone()), gio::Cancellable::NONE, move |res| {
                if let Ok(f) = res {
                    if let Some(path) = f.path() {
                        match sys::run(
                            "nmcli",
                            &["connection", "import", "type", "wireguard", "file", &path.to_string_lossy()],
                        ) {
                            Ok(_) => s.toast("WireGuard connection added"),
                            Err(e) => s.toast(&e),
                        }
                    }
                }
            });
        });
    }
    g_vpn.add(&imp);
    p.add(&g_vpn);

    let g_info = adw::PreferencesGroup::builder().title("This laptop").build();
    g_info.add(&info_row("Addresses", &sys::ip_addresses()));
    p.add(&g_info);
    p
}

fn wifi_connect(state: &Rc<App>, dialog: &adw::PreferencesDialog, n: &sys::WifiNetwork) {
    let ssid = n.ssid.clone();
    let go = {
        let s = state.clone();
        let ssid = ssid.clone();
        move |pw: Option<String>| {
            s.toast(&format!("Joining {ssid}…"));
            let s2 = s.clone();
            let ssid2 = ssid.clone();
            run_bg(
                move || {
                    let mut a = vec!["device", "wifi", "connect", ssid2.as_str()];
                    if let Some(p) = pw.as_deref() {
                        a.extend(["password", p]);
                    }
                    sys::run("nmcli", &a)
                },
                move |r| {
                    match r {
                        Ok(_) => s2.toast("Connected"),
                        Err(e) => s2.toast(&format!("Couldn't join: {e}")),
                    }
                    window::refresh_status(&s2);
                },
            );
        }
    };
    if !n.secure {
        go(None);
        return;
    }
    // Known network? Try without asking first.
    let known = sys::run("nmcli", &["-t", "-f", "NAME", "connection", "show"])
        .map(|o| o.lines().any(|l| l == ssid))
        .unwrap_or(false);
    if known {
        let s = state.clone();
        let ssid2 = ssid.clone();
        run_bg(
            move || sys::run("nmcli", &["connection", "up", &ssid2]),
            move |r| {
                if let Err(e) = r {
                    s.toast(&e);
                }
                window::refresh_status(&s);
            },
        );
        return;
    }
    let a = adw::AlertDialog::new(Some(&format!("Join “{ssid}”")), None);
    let entry = gtk::PasswordEntry::builder()
        .show_peek_icon(true)
        .placeholder_text("Password")
        .activates_default(true)
        .build();
    a.set_extra_child(Some(&entry));
    a.add_response("cancel", "Cancel");
    a.add_response("join", "Join");
    a.set_response_appearance("join", adw::ResponseAppearance::Suggested);
    a.set_default_response(Some("join"));
    a.connect_response(None, move |_, r| {
        if r == "join" {
            go(Some(entry.text().to_string()));
        }
    });
    a.present(Some(dialog));
}

// ======================================================================== Bluetooth

type Refresher = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

fn bt_icon(kind: &str) -> &'static str {
    match kind {
        k if k.contains("headset") || k.contains("headphones") || k.contains("audio-card") => {
            "audio-headphones-symbolic"
        }
        k if k.contains("mouse") => "input-mouse-symbolic",
        k if k.contains("keyboard") => "input-keyboard-symbolic",
        k if k.contains("gaming") => "input-gaming-symbolic",
        k if k.contains("phone") => "phone-symbolic",
        _ => "bluetooth-active-symbolic",
    }
}

fn bluetooth_page(state: &Rc<App>) -> adw::PreferencesPage {
    let p = page("Bluetooth", "bluetooth-active-symbolic");
    let g = adw::PreferencesGroup::new();
    let power = adw::SwitchRow::builder()
        .title("Bluetooth")
        .subtitle("Turn off to save a little battery when you're not using AirPods, headphones or a mouse")
        .active(sys::bt_powered())
        .build();
    power.connect_active_notify(|r| {
        sys::spawn("bluetoothctl", &["power", if r.is_active() { "on" } else { "off" }]);
    });
    g.add(&power);
    p.add(&g);

    let g_dev = adw::PreferencesGroup::builder()
        .title("Devices")
        .description("AirPods: open the case near the laptop, hold the button on the back until the light flashes white, then press Search.")
        .build();
    let scan = gtk::Button::builder()
        .label("Search")
        .css_classes(["flat"])
        .build();
    g_dev.set_header_suffix(Some(&scan));
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::new(RefCell::new(Vec::new()));
    // Holder so row buttons can trigger a refresh of the list they live in.
    let refresher: Refresher = Rc::new(RefCell::new(None));
    let fill: Rc<dyn Fn()> = {
        let g = g_dev.clone();
        let rows = rows.clone();
        let s = state.clone();
        let refresher = refresher.clone();
        Rc::new(move || {
            clear_group(&g, &rows);
            let devs = sys::bt_devices();
            if devs.is_empty() {
                let r = adw::ActionRow::builder()
                    .title("No devices yet")
                    .subtitle("Put your AirPods, headphones or mouse in pairing mode, then press Search")
                    .build();
                g.add(&r);
                rows.borrow_mut().push(r.upcast());
            }
            for d in devs {
                let status = if d.connected {
                    match d.battery {
                        Some(b) => format!("Connected · battery {b}%"),
                        None => "Connected".to_string(),
                    }
                } else if d.paired {
                    "Paired — not connected".to_string()
                } else {
                    "Available to pair".to_string()
                };
                let r = adw::ActionRow::builder()
                    .title(glib::markup_escape_text(if d.name.is_empty() { &d.mac } else { &d.name }))
                    .subtitle(status)
                    .build();
                r.add_prefix(&gtk::Image::from_icon_name(bt_icon(&d.icon)));
                let label = if d.connected {
                    "Disconnect"
                } else if d.paired {
                    "Connect"
                } else {
                    "Pair"
                };
                let b = gtk::Button::builder().label(label).valign(gtk::Align::Center).build();
                if !d.connected && !d.paired {
                    b.add_css_class("suggested-action");
                }
                let mac = d.mac.clone();
                let name = if d.name.is_empty() { d.mac.clone() } else { d.name.clone() };
                let connected = d.connected;
                let paired = d.paired;
                let s2 = s.clone();
                let refresher_b = refresher.clone();
                b.connect_clicked(move |b| {
                    b.set_sensitive(false);
                    b.set_label(if connected { "Disconnecting…" } else { "Connecting…" });
                    let mac = mac.clone();
                    let s3 = s2.clone();
                    let name = name.clone();
                    let refresher = refresher_b.clone();
                    run_bg(
                        move || {
                            if connected {
                                return sys::run("bluetoothctl", &["disconnect", &mac]).map(|_| false);
                            }
                            if !paired {
                                sys::run("bluetoothctl", &["--timeout", "20", "pair", &mac])?;
                            }
                            let _ = sys::run("bluetoothctl", &["trust", &mac]);
                            // AirPods sometimes need a second try right after pairing.
                            let mut last = Err(String::new());
                            for _ in 0..3 {
                                last = sys::run("bluetoothctl", &["--timeout", "15", "connect", &mac]);
                                if last.is_ok() {
                                    break;
                                }
                                std::thread::sleep(std::time::Duration::from_secs(2));
                            }
                            last.map(|_| true)
                        },
                        move |r| {
                            match r {
                                Ok(true) => s3.toast(&format!("{name} connected — sound now plays through it")),
                                Ok(false) => s3.toast(&format!("{name} disconnected")),
                                Err(e) => s3.toast(&format!(
                                    "Couldn't connect to {name}. Put it in pairing mode and try again. ({})",
                                    e.lines().last().unwrap_or("")
                                )),
                            }
                            if let Some(f) = refresher.borrow().as_ref() {
                                f();
                            }
                        },
                    );
                });
                r.add_suffix(&b);
                if d.paired {
                    let forget = gtk::Button::builder()
                        .icon_name("user-trash-symbolic")
                        .tooltip_text("Forget this device")
                        .css_classes(["flat", "circular"])
                        .valign(gtk::Align::Center)
                        .build();
                    let mac = d.mac.clone();
                    let refresher = refresher.clone();
                    forget.connect_clicked(move |_| {
                        let mac = mac.clone();
                        let refresher = refresher.clone();
                        run_bg(
                            move || sys::run("bluetoothctl", &["remove", &mac]),
                            move |_| {
                                if let Some(f) = refresher.borrow().as_ref() {
                                    f();
                                }
                            },
                        );
                    });
                    r.add_suffix(&forget);
                }
                g.add(&r);
                rows.borrow_mut().push(r.upcast());
            }
        })
    };
    *refresher.borrow_mut() = Some(fill.clone());
    fill();
    {
        let fill = fill.clone();
        scan.connect_clicked(move |b| {
            b.set_sensitive(false);
            b.set_label("Searching…");
            let b = b.clone();
            let fill = fill.clone();
            run_bg(
                || {
                    let _ = sys::run("bluetoothctl", &["power", "on"]);
                    sys::run("bluetoothctl", &["--timeout", "12", "scan", "on"])
                },
                move |_| {
                    fill();
                    b.set_label("Search");
                    b.set_sensitive(true);
                },
            );
        });
    }
    p.add(&g_dev);
    p
}

// ======================================================================== Display

fn display_page(state: &Rc<App>, settings: &Rc<RefCell<Settings>>) -> adw::PreferencesPage {
    let p = page("Display", "video-display-symbolic");
    let g = adw::PreferencesGroup::builder().title("Brightness").build();
    if let Some((cur, max)) = sys::brightness() {
        let row = adw::ActionRow::builder().title("Screen").build();
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 1.0, 100.0, 1.0);
        scale.set_value((cur / max * 100.0).round());
        scale.set_hexpand(true);
        scale.set_width_request(320);
        scale.connect_value_changed(|s| sys::set_brightness_percent(s.value()));
        row.add_prefix(&gtk::Image::from_icon_name("display-brightness-symbolic"));
        row.add_suffix(&scale);
        g.add(&row);
    }
    p.add(&g);

    let g_out = adw::PreferencesGroup::builder()
        .title("Displays")
        .description("External monitors connect through either USB-C port.")
        .build();
    let scales = [1.0, 1.25, 1.5, 1.75, 2.0];
    let labels = ["100%", "125%", "150%", "175%", "200%"];
    for o in sys::outputs() {
        let row = adw::ComboRow::builder()
            .title(glib::markup_escape_text(&o.description))
            .subtitle(format!("{} · {}", o.name, o.mode))
            .model(&gtk::StringList::new(&labels))
            .selected(
                scales
                    .iter()
                    .position(|s| (s - o.scale).abs() < 0.01)
                    .unwrap_or(4) as u32,
            )
            .build();
        let name = o.name.clone();
        let st = settings.clone();
        let s = state.clone();
        row.connect_selected_notify(move |r| {
            let v = scales[r.selected() as usize % scales.len()];
            sys::sway(&format!("output {name} scale {v}"));
            if name.starts_with("eDP") {
                st.borrow_mut().display_scale = v;
                save(&s, &st.borrow());
            }
        });
        g_out.add(&row);
        if !o.name.starts_with("eDP") {
            let en = adw::SwitchRow::builder()
                .title(format!("Use {}", o.name))
                .active(o.active)
                .build();
            let name = o.name.clone();
            en.connect_active_notify(move |r| {
                sys::sway(&format!(
                    "output {name} {}",
                    if r.is_active() { "enable" } else { "disable" }
                ));
            });
            g_out.add(&en);
        }
    }
    p.add(&g_out);
    p
}

// ======================================================================== Sound

fn volume_row(title: &str, icon: &str, target: &'static str) -> Option<adw::ActionRow> {
    let (vol, muted) = sys::volume(target)?;
    let row = adw::ActionRow::builder().title(title).build();
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    scale.set_value((vol * 100.0).round());
    scale.set_hexpand(true);
    scale.set_width_request(300);
    scale.connect_value_changed(move |s| sys::set_volume(target, s.value() / 100.0));
    let mute = gtk::ToggleButton::builder()
        .icon_name(icon)
        .active(!muted)
        .valign(gtk::Align::Center)
        .css_classes(["flat", "circular"])
        .tooltip_text("Mute")
        .build();
    mute.connect_toggled(move |b| sys::set_mute(target, !b.is_active()));
    row.add_prefix(&mute);
    row.add_suffix(&scale);
    Some(row)
}

fn device_combo(title: &str, kind: &str) -> Option<adw::ComboRow> {
    let devs = sys::audio_devices(kind);
    if devs.is_empty() {
        return None;
    }
    let names: Vec<&str> = devs.iter().map(|d| d.name.as_str()).collect();
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(&names))
        .selected(devs.iter().position(|d| d.default).unwrap_or(0) as u32)
        .build();
    row.connect_selected_notify(move |r| {
        if let Some(d) = devs.get(r.selected() as usize) {
            sys::spawn("wpctl", &["set-default", &d.id]);
        }
    });
    Some(row)
}

fn sound_page() -> adw::PreferencesPage {
    let p = page("Sound", "audio-speakers-symbolic");
    let g_out = adw::PreferencesGroup::builder().title("Output").build();
    if let Some(c) = device_combo("Play sound through", "Sinks:") {
        g_out.add(&c);
    }
    if let Some(r) = volume_row("Volume", "audio-volume-high-symbolic", "@DEFAULT_AUDIO_SINK@") {
        g_out.add(&r);
    }
    p.add(&g_out);
    let g_in = adw::PreferencesGroup::builder()
        .title("Input")
        .description("The built-in microphone is quiet under Linux — a headset works better for calls.")
        .build();
    if let Some(c) = device_combo("Microphone", "Sources:") {
        g_in.add(&c);
    }
    if let Some(r) = volume_row("Input level", "audio-input-microphone-symbolic", "@DEFAULT_AUDIO_SOURCE@") {
        g_in.add(&r);
    }
    p.add(&g_in);
    p
}

// ======================================================================== Keyboard & trackpad

fn input_page(state: &Rc<App>, settings: &Rc<RefCell<Settings>>) -> adw::PreferencesPage {
    let p = page("Keyboard", "input-keyboard-symbolic");
    let cur = settings.borrow().clone();

    let g_kb = adw::PreferencesGroup::builder().title("Keyboard").build();
    let cmd = adw::SwitchRow::builder()
        .title("⌘ acts as Ctrl on Windows and Linux")
        .subtitle("So ⌘C / ⌘V copy and paste like on a Mac. Mac sessions always get a real ⌘.")
        .active(cur.cmd_as_ctrl)
        .build();
    g_kb.add(&cmd);
    g_kb.add(&info_row("Back to workspaces", "Ctrl + Alt + Esc"));
    g_kb.add(&info_row("Open terminal", "Ctrl + Alt + T"));
    p.add(&g_kb);

    let g_tp = adw::PreferencesGroup::builder().title("Trackpad").build();
    let natural = adw::SwitchRow::builder()
        .title("Natural scrolling")
        .subtitle("Content moves with your fingers, like macOS")
        .active(cur.natural_scroll)
        .build();
    let tap = adw::SwitchRow::builder()
        .title("Tap to click")
        .active(cur.tap_to_click)
        .build();
    let speed_row = adw::ActionRow::builder().title("Pointer speed").build();
    let speed = gtk::Scale::with_range(gtk::Orientation::Horizontal, -1.0, 1.0, 0.05);
    speed.set_value(cur.pointer_speed);
    speed.set_hexpand(true);
    speed.set_width_request(300);
    speed_row.add_suffix(&speed);
    g_tp.add(&natural);
    g_tp.add(&tap);
    g_tp.add(&speed_row);
    g_tp.add(&info_row("Back to workspaces", "Swipe up with four fingers"));
    p.add(&g_tp);

    macro_rules! bind_switch {
        ($row:expr, $field:ident) => {{
            let st = settings.clone();
            let s = state.clone();
            $row.connect_active_notify(move |r| {
                st.borrow_mut().$field = r.is_active();
                save(&s, &st.borrow());
            });
        }};
    }
    bind_switch!(cmd, cmd_as_ctrl);
    bind_switch!(natural, natural_scroll);
    bind_switch!(tap, tap_to_click);
    {
        let st = settings.clone();
        let s = state.clone();
        speed.connect_value_changed(move |sc| {
            st.borrow_mut().pointer_speed = sc.value();
            save(&s, &st.borrow());
        });
    }
    p
}

// ======================================================================== Power

fn power_page(state: &Rc<App>, settings: &Rc<RefCell<Settings>>) -> adw::PreferencesPage {
    let p = page("Battery & Power", "battery-good-symbolic");
    let b = sys::battery();
    let g = adw::PreferencesGroup::builder().title("Battery").build();
    if b.present {
        g.add(&info_row("Charge", &format!("{}% · {}", b.percent, b.status)));
        if let Some(w) = b.watts {
            g.add(&info_row("Power draw", &format!("{w:.1} W")));
        }
        if let Some(h) = b.health {
            g.add(&info_row("Battery health", &format!("{h}% of original capacity")));
        }
        if let Some(c) = b.cycles {
            g.add(&info_row("Charge cycles", &c.to_string()));
        }
    } else {
        g.add(&info_row("Battery", "Not found"));
    }
    p.add(&g);

    let cur = settings.borrow().clone();
    let g2 = adw::PreferencesGroup::builder().title("When I…").build();
    let lid_opts = [
        ("poweroff", "Shut down (most reliable)"),
        ("suspend", "Sleep"),
        ("hibernate", "Hibernate"),
        ("nothing", "Do nothing"),
    ];
    let lid = adw::ComboRow::builder()
        .title("Close the lid")
        .subtitle("Remote sessions keep running on the other computer either way")
        .model(&gtk::StringList::new(&lid_opts.map(|(_, l)| l)))
        .selected(lid_opts.iter().position(|(k, _)| *k == cur.lid_action).unwrap_or(0) as u32)
        .build();
    let lock_opts: [(u32, &str); 5] = [
        (0, "Never"),
        (5, "After 5 minutes"),
        (10, "After 10 minutes"),
        (15, "After 15 minutes"),
        (30, "After 30 minutes"),
    ];
    let lock = adw::ComboRow::builder()
        .title("Leave it idle — lock the screen")
        .model(&gtk::StringList::new(&lock_opts.map(|(_, l)| l)))
        .selected(lock_opts.iter().position(|(m, _)| *m == cur.lock_minutes).unwrap_or(2) as u32)
        .build();
    {
        let st = settings.clone();
        let s = state.clone();
        lid.connect_selected_notify(move |r| {
            st.borrow_mut().lid_action = lid_opts[r.selected() as usize % lid_opts.len()].0.into();
            save(&s, &st.borrow());
        });
    }
    {
        let st = settings.clone();
        let s = state.clone();
        lock.connect_selected_notify(move |r| {
            st.borrow_mut().lock_minutes = lock_opts[r.selected() as usize % lock_opts.len()].0;
            save(&s, &st.borrow());
            sys::spawn("thinbook-idle", &["--restart"]);
        });
    }
    g2.add(&lid);
    g2.add(&lock);
    p.add(&g2);
    p
}

// ======================================================================== System

fn system_page(state: &Rc<App>, dialog: &adw::PreferencesDialog) -> adw::PreferencesPage {
    let p = page("System", "computer-symbolic");

    // Updates
    let g_up = adw::PreferencesGroup::builder().title("Updates").build();
    g_up.add(&info_row("Version", &sys::os_version()));
    let (up, up_btn) = button_row_suffix(
        "Check for updates",
        "Downloads the latest ThinBook build. The previous version stays in the boot menu.",
        "Update",
    );
    up_btn.add_css_class("suggested-action");
    up_btn.connect_clicked(|_| sys::open_terminal(Some("sudo thinbook-update")));
    g_up.add(&up);
    p.add(&g_up);

    // Diagnostics
    let g_diag = adw::PreferencesGroup::builder().title("Diagnostics").build();
    if let Some(t) = sys::cpu_temp() {
        g_diag.add(&info_row("CPU temperature", &format!("{t:.0} °C")));
    }
    if let Some(f) = sys::fan_rpm() {
        g_diag.add(&info_row(
            "Fan",
            &if f < 1300 {
                format!("Quiet ({f} rpm)")
            } else {
                format!("{f} rpm")
            },
        ));
    }
    if let Some((used, total)) = sys::memory_used_mb() {
        g_diag.add(&info_row("Memory in use", &format!("{used} MB of {total} MB")));
    }
    g_diag.add(&info_row("Up for", &sys::uptime()));
    let ping = adw::EntryRow::builder()
        .title("Test a connection (address)")
        .show_apply_button(true)
        .build();
    {
        let s = state.clone();
        ping.connect_apply(move |e| {
            let host = e.text().trim().to_string();
            if host.is_empty() {
                return;
            }
            sys::open_terminal(Some(&format!(
                "echo 'Testing {host}…'; ping -c 4 -W 2 '{host}'; echo; tracepath -m 12 '{host}'"
            )));
            s.toast("Opened the test in Terminal");
        });
    }
    g_diag.add(&ping);
    p.add(&g_diag);

    // Tools
    let g_tools = adw::PreferencesGroup::builder()
        .title("Terminal")
        .description("Claude Code (claude) and Cursor Agent (cursor-agent) are installed and can help diagnose problems.")
        .build();
    let (t, t_btn) = button_row_suffix("Open terminal", "Also: Ctrl + Alt + T", "Open");
    t_btn.connect_clicked(|_| sys::open_terminal(None));
    g_tools.add(&t);
    let (c, c_btn) = button_row_suffix("Ask Claude Code for help", "Opens Claude Code in the terminal", "Start");
    c_btn.connect_clicked(|_| sys::open_terminal(Some("cd ~ && claude")));
    g_tools.add(&c);
    p.add(&g_tools);

    // Backup & recovery
    let g_rec = adw::PreferencesGroup::builder().title("Backup & Recovery").build();
    let (bk, bk_btn) = button_row_suffix(
        "Back up workspaces",
        "Saves your workspaces (without passwords) to the Shared folder",
        "Back Up",
    );
    {
        let s = state.clone();
        bk_btn.connect_clicked(move |_| {
            let dir = config::shared_dir();
            let _ = std::fs::create_dir_all(&dir);
            let stamp = glib::DateTime::now_local()
                .ok()
                .and_then(|d| d.format("%Y-%m-%d").ok())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let dest = dir.join(format!("thinbook-backup-{stamp}.tar.gz"));
            let cfg = config::config_dir();
            match sys::run(
                "tar",
                &[
                    "-czf",
                    &dest.to_string_lossy(),
                    "-C",
                    &cfg.to_string_lossy(),
                    "workspaces.toml",
                    "settings.toml",
                ],
            ) {
                Ok(_) => s.toast(&format!("Saved {}", dest.display())),
                Err(e) => s.toast(&e),
            }
        });
    }
    g_rec.add(&bk);
    let (rs, rs_btn) = button_row_suffix("Restore workspaces", "From a backup file", "Restore…");
    {
        let s = state.clone();
        rs_btn.connect_clicked(move |_| {
            let fd = gtk::FileDialog::builder().title("Choose a ThinBook backup").build();
            let s = s.clone();
            fd.open(Some(&s.window.clone()), gio::Cancellable::NONE, move |res| {
                let Ok(f) = res else { return };
                let Some(path) = f.path() else { return };
                let cfg = config::config_dir();
                let _ = std::fs::create_dir_all(&cfg);
                match sys::run("tar", &["-xzf", &path.to_string_lossy(), "-C", &cfg.to_string_lossy()]) {
                    Ok(_) => {
                        *s.workspaces.borrow_mut() = config::load_workspaces();
                        apply(&config::load_settings());
                        window::rebuild(&s);
                        window::check_all(&s);
                        s.toast("Restored");
                    }
                    Err(e) => s.toast(&e),
                }
            });
        });
    }
    g_rec.add(&rs);
    let (rl, rl_btn) = button_row_suffix("Reload the interface", "If something on screen looks stuck", "Reload");
    rl_btn.connect_clicked(|_| sys::sway("reload"));
    g_rec.add(&rl);
    let (fr, fr_btn) = button_row_suffix(
        "Factory reset",
        "Deletes all workspaces, passwords, Wi-Fi and Bluetooth pairings",
        "Reset…",
    );
    fr_btn.add_css_class("destructive-action");
    {
        let d = dialog.clone();
        fr_btn.connect_clicked(move |_| {
            let a = adw::AlertDialog::new(
                Some("Reset this laptop?"),
                Some("All workspaces, saved passwords, Wi-Fi networks and Bluetooth devices are deleted, then the laptop restarts. Your remote computers aren't affected."),
            );
            a.add_response("cancel", "Cancel");
            a.add_response("reset", "Reset");
            a.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
            a.connect_response(None, |_, r| {
                if r == "reset" {
                    sys::open_terminal(Some("sudo thinbook-factory-reset"));
                }
            });
            a.present(Some(&d));
        });
    }
    g_rec.add(&fr);
    if sys::is_live_system() {
        let (ins, ins_btn) = button_row_suffix(
            "Install to this Mac",
            "Erases the internal drive and installs ThinBook",
            "Install…",
        );
        ins_btn.add_css_class("suggested-action");
        ins_btn.connect_clicked(|_| sys::open_terminal(Some("sudo thinbook-install")));
        g_rec.add(&ins);
    }
    p.add(&g_rec);
    p
}
