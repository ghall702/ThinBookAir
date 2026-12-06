//! The home screen: clock, workspace cards, running sessions and status bar.

use crate::config::{self, Protocol, Workspace};
use crate::session;
use crate::sys::{self, Reach};
use adw::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub struct Running {
    pub pid: Arc<AtomicU32>,
    pub ws_num: u32,
    pub user_stop: Cell<bool>,
}

pub struct App {
    pub window: adw::ApplicationWindow,
    toasts: adw::ToastOverlay,
    flow: gtk::FlowBox,
    sessions_box: gtk::Box,
    sessions_section: gtk::Box,
    clock: gtk::Label,
    date: gtk::Label,
    net_icon: gtk::Image,
    net_label: gtk::Label,
    vpn_label: gtk::Label,
    vpn_icon: gtk::Image,
    batt_icon: gtk::Image,
    batt_label: gtk::Label,
    pub workspaces: RefCell<Vec<Workspace>>,
    running: RefCell<HashMap<String, Rc<Running>>>,
    status_widgets: RefCell<HashMap<String, (gtk::Label, gtk::Label)>>,
    status_cache: RefCell<HashMap<String, (String, String)>>,
    last_check: Cell<Option<Instant>>,
    next_ws: Cell<u32>,
}

impl App {
    pub fn toast(&self, msg: &str) {
        let t = adw::Toast::new(msg);
        t.set_timeout(4);
        self.toasts.add_toast(t);
    }
}

pub fn build(app: &adw::Application) -> Rc<App> {
    // ----- header
    let header = adw::HeaderBar::new();
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    let brand = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let logo = gtk::Image::from_icon_name("weather-overcast-symbolic");
    logo.add_css_class("brand-logo");
    let brand_label = gtk::Label::new(Some("ThinBook"));
    brand_label.add_css_class("brand");
    brand.append(&logo);
    brand.append(&brand_label);
    header.set_title_widget(Some(&brand));

    let power_btn = gtk::MenuButton::builder()
        .icon_name("system-shutdown-symbolic")
        .tooltip_text("Power")
        .build();
    let settings_btn = gtk::Button::builder()
        .icon_name("emblem-system-symbolic")
        .tooltip_text("Settings")
        .build();
    let term_btn = gtk::Button::builder()
        .tooltip_text("Terminal — Claude Code and Cursor Agent are available here")
        .build();
    let term_content = adw::ButtonContent::builder()
        .icon_name("utilities-terminal-symbolic")
        .label("Terminal")
        .build();
    term_btn.set_child(Some(&term_content));
    header.pack_end(&power_btn);
    header.pack_end(&settings_btn);
    header.pack_end(&term_btn);

    // ----- hero (clock)
    let clock = gtk::Label::new(None);
    clock.add_css_class("clock");
    clock.set_xalign(0.0);
    let date = gtk::Label::new(None);
    date.add_css_class("date");
    date.set_xalign(0.0);
    let hero = gtk::Box::new(gtk::Orientation::Vertical, 0);
    hero.append(&clock);
    hero.append(&date);

    // ----- active sessions
    let sessions_section = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let s_title = gtk::Label::new(Some("Connected"));
    s_title.add_css_class("section-title");
    s_title.set_xalign(0.0);
    let sessions_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    sessions_section.append(&s_title);
    sessions_section.append(&sessions_box);
    sessions_section.set_visible(false);

    // ----- workspaces
    let ws_title = gtk::Label::new(Some("Workspaces"));
    ws_title.add_css_class("section-title");
    ws_title.set_xalign(0.0);
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .homogeneous(true)
        .min_children_per_line(2)
        .max_children_per_line(4)
        .column_spacing(18)
        .row_spacing(18)
        .build();

    let body = gtk::Box::new(gtk::Orientation::Vertical, 28);
    body.set_margin_top(36);
    body.set_margin_bottom(36);
    body.set_margin_start(36);
    body.set_margin_end(36);
    body.append(&hero);
    body.append(&sessions_section);
    let ws_section = gtk::Box::new(gtk::Orientation::Vertical, 14);
    ws_section.append(&ws_title);
    ws_section.append(&flow);
    body.append(&ws_section);

    let clamp = adw::Clamp::builder()
        .maximum_size(1180)
        .tightening_threshold(900)
        .child(&body)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .vexpand(true)
        .build();

    // ----- status bar
    let statusbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    statusbar.add_css_class("statusbar");
    let net_icon = gtk::Image::from_icon_name("network-wireless-symbolic");
    let net_label = gtk::Label::new(None);
    let vpn_icon = gtk::Image::from_icon_name("network-vpn-symbolic");
    let vpn_label = gtk::Label::new(None);
    let hint = gtk::Label::new(Some("Ctrl + Alt + Esc returns here from any session"));
    hint.add_css_class("dim-label");
    hint.set_hexpand(true);
    let batt_icon = gtk::Image::from_icon_name("battery-good-symbolic");
    let batt_label = gtk::Label::new(None);
    for w in [
        net_icon.upcast_ref::<gtk::Widget>(),
        net_label.upcast_ref(),
        vpn_icon.upcast_ref(),
        vpn_label.upcast_ref(),
    ] {
        statusbar.append(w);
    }
    vpn_icon.set_margin_start(14);
    statusbar.append(&hint);
    statusbar.append(&batt_icon);
    statusbar.append(&batt_label);

    // ----- live USB banner
    let banner = adw::Banner::builder()
        .title("Running from the USB stick — nothing is saved until you install")
        .button_label("Install to this Mac")
        .revealed(sys::is_live_system())
        .build();

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&banner);
    content.append(&scroller);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&content));
    view.add_bottom_bar(&statusbar);

    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&view));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("ThinBook")
        .default_width(1440)
        .default_height(900)
        .content(&toasts)
        .build();

    crate::appearance::decorate_window(&window, &config::load_settings());
    let state = Rc::new(App {
        window,
        toasts,
        flow,
        sessions_box,
        sessions_section,
        clock,
        date,
        net_icon,
        net_label,
        vpn_label,
        vpn_icon,
        batt_icon,
        batt_label,
        workspaces: RefCell::new(config::load_workspaces()),
        running: RefCell::new(HashMap::new()),
        status_widgets: RefCell::new(HashMap::new()),
        status_cache: RefCell::new(HashMap::new()),
        last_check: Cell::new(None),
        next_ws: Cell::new(3),
    });

    // ----- actions
    {
        let s = state.clone();
        settings_btn.connect_clicked(move |_| crate::settings::open(&s));
    }
    term_btn.connect_clicked(|_| sys::open_terminal(None));
    power_btn.set_popover(Some(&power_popover(&state)));
    {
        let s = state.clone();
        banner.connect_button_clicked(move |_| confirm_install(&s));
    }
    {
        let s = state.clone();
        state.window.connect_is_active_notify(move |w| {
            if w.is_active() {
                let stale = s
                    .last_check
                    .get()
                    .map(|t| t.elapsed().as_secs() > 20)
                    .unwrap_or(true);
                if stale {
                    check_all(&s);
                }
                refresh_status(&s);
            }
        });
    }

    rebuild(&state);
    refresh_status(&state);
    check_all(&state);
    {
        let s = state.clone();
        // A 20-second tick for the clock and status bar; nothing else runs in the background.
        glib::timeout_add_seconds_local(20, move || {
            if s.window.is_visible() {
                refresh_status(&s);
            }
            let st = config::load_settings();
            if st.theme == "system" {
                crate::appearance::apply(&st);
            }
            glib::ControlFlow::Continue
        });
    }

    // Auto-connect to the default workspace.
    if !sys::demo_mode() {
        let first = state
            .workspaces
            .borrow()
            .iter()
            .find(|w| w.autoconnect)
            .map(|w| w.id.clone());
        if let Some(id) = first {
            let s = state.clone();
            glib::timeout_add_seconds_local_once(2, move || connect(&s, &id));
        }
    }

    state
}

fn power_popover(state: &Rc<App>) -> gtk::Popover {
    let pop = gtk::Popover::new();
    let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
    col.set_margin_top(6);
    col.set_margin_bottom(6);
    col.set_margin_start(6);
    col.set_margin_end(6);
    let items: [(&str, &str, &[&str]); 4] = [
        ("system-lock-screen-symbolic", "Lock", &["thinbook-lock"]),
        ("weather-clear-night-symbolic", "Sleep", &["systemctl", "suspend"]),
        ("system-reboot-symbolic", "Restart", &["systemctl", "reboot"]),
        ("system-shutdown-symbolic", "Shut Down", &["systemctl", "poweroff"]),
    ];
    for (icon, label, cmd) in items {
        let b = gtk::Button::builder().css_classes(["flat"]).build();
        b.set_child(Some(
            &adw::ButtonContent::builder()
                .icon_name(icon)
                .label(label)
                .halign(gtk::Align::Start)
                .build(),
        ));
        let cmd: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
        let p = pop.clone();
        let s = state.clone();
        b.connect_clicked(move |_| {
            p.popdown();
            if sys::demo_mode() {
                return;
            }
            if let Err(e) = sys::run(&cmd[0], &cmd[1..].iter().map(|s| s.as_str()).collect::<Vec<_>>()) {
                s.toast(&e);
            }
        });
        col.append(&b);
    }
    pop.set_child(Some(&col));
    pop
}

fn confirm_install(state: &Rc<App>) {
    let d = adw::AlertDialog::new(
        Some("Install ThinBook on this Mac?"),
        Some("This erases everything on the Mac's internal drive, including macOS, and installs ThinBook. You'll choose a password that's asked each time the Mac starts.\n\nmacOS can be put back later with Internet Recovery (hold ⌥⌘R at startup)."),
    );
    d.add_response("cancel", "Cancel");
    d.add_response("install", "Erase and Install");
    d.set_response_appearance("install", adw::ResponseAppearance::Destructive);
    d.set_default_response(Some("cancel"));
    d.set_close_response("cancel");
    d.connect_response(None, |_, r| {
        if r == "install" {
            sys::open_terminal(Some("sudo thinbook-install"));
        }
    });
    d.present(Some(&state.window));
}

/// Rebuild the workspace cards.
pub fn rebuild(state: &Rc<App>) {
    state.flow.remove_all();
    state.status_widgets.borrow_mut().clear();
    let list = state.workspaces.borrow().clone();
    for ws in &list {
        let card = workspace_card(state, ws);
        state.flow.insert(&card, -1);
    }
    state.flow.insert(&add_card(state), -1);
    refresh_sessions(state);
}

fn workspace_card(state: &Rc<App>, ws: &Workspace) -> gtk::Widget {
    let tile = gtk::Box::new(gtk::Orientation::Vertical, 0);
    tile.add_css_class("tile");
    tile.add_css_class(&format!("tile-{}", ws.color));
    tile.set_halign(gtk::Align::Start);
    let icon = gtk::Image::from_icon_name(config::icon_name(&ws.icon));
    icon.set_pixel_size(34);
    icon.set_vexpand(true);
    icon.set_valign(gtk::Align::Center);
    tile.append(&icon);

    let name = gtk::Label::new(Some(&ws.name));
    name.add_css_class("card-title");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let sub = gtk::Label::new(Some(&ws.subtitle()));
    sub.add_css_class("card-subtitle");
    sub.set_xalign(0.0);
    sub.set_ellipsize(gtk::pango::EllipsizeMode::Middle);

    let dot = gtk::Label::new(Some("●"));
    dot.add_css_class("status-dot");
    let status = gtk::Label::new(None);
    status.add_css_class("card-status");
    status.set_xalign(0.0);
    let srow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    srow.append(&dot);
    srow.append(&status);
    if ws.autoconnect {
        let badge = gtk::Label::new(Some("Default"));
        badge.add_css_class("badge");
        badge.set_hexpand(true);
        badge.set_halign(gtk::Align::End);
        srow.append(&badge);
    }

    let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
    col.append(&tile);
    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_height_request(10);
    col.append(&spacer);
    col.append(&name);
    col.append(&sub);
    let spacer2 = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer2.set_height_request(6);
    col.append(&spacer2);
    col.append(&srow);

    let btn = gtk::Button::builder()
        .child(&col)
        .css_classes(["card", "ws-card"])
        .tooltip_text(format!("Connect to {}", ws.name))
        .build();
    {
        let s = state.clone();
        let id = ws.id.clone();
        btn.connect_clicked(move |_| connect(&s, &id));
    }

    let edit = gtk::Button::builder()
        .icon_name("document-edit-symbolic")
        .css_classes(["flat", "circular", "card-edit"])
        .tooltip_text("Edit")
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .margin_top(10)
        .margin_end(10)
        .build();
    {
        let s = state.clone();
        let w = ws.clone();
        edit.connect_clicked(move |_| crate::editor::open(&s, Some(w.clone())));
    }

    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&btn));
    overlay.add_overlay(&edit);

    state
        .status_widgets
        .borrow_mut()
        .insert(ws.id.clone(), (dot.clone(), status.clone()));
    let cached = state.status_cache.borrow().get(&ws.id).cloned();
    match cached {
        Some((cls, text)) => set_status(&dot, &status, &cls, &text),
        None => set_status(&dot, &status, "unknown", "Checking…"),
    }
    if state.running.borrow().contains_key(&ws.id) {
        set_status(&dot, &status, "connected", "Connected");
    }
    overlay.upcast()
}

fn add_card(state: &Rc<App>) -> gtk::Widget {
    let icon = gtk::Image::from_icon_name("list-add-symbolic");
    icon.set_pixel_size(28);
    let label = gtk::Label::new(Some("Add workspace"));
    label.add_css_class("card-title");
    let hint = gtk::Label::new(Some("Windows, Mac, Linux or server"));
    hint.add_css_class("card-subtitle");
    let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
    col.set_valign(gtk::Align::Center);
    col.append(&icon);
    col.append(&label);
    col.append(&hint);
    let btn = gtk::Button::builder()
        .child(&col)
        .css_classes(["card", "ws-card", "add-card"])
        .build();
    let s = state.clone();
    btn.connect_clicked(move |_| crate::editor::open(&s, None));
    btn.upcast()
}

fn set_status(dot: &gtk::Label, label: &gtk::Label, cls: &str, text: &str) {
    for c in ["online", "offline", "unknown", "connected"] {
        dot.remove_css_class(c);
    }
    dot.add_css_class(cls);
    label.set_text(text);
}

fn update_status(state: &Rc<App>, id: &str, cls: &str, text: &str) {
    state
        .status_cache
        .borrow_mut()
        .insert(id.to_string(), (cls.to_string(), text.to_string()));
    if let Some((d, l)) = state.status_widgets.borrow().get(id) {
        set_status(d, l, cls, text);
    }
}

/// Check every workspace host in the background (TCP connect, 1.5 s timeout).
pub fn check_all(state: &Rc<App>) {
    state.last_check.set(Some(Instant::now()));
    let list = state.workspaces.borrow().clone();
    for ws in list {
        if state.running.borrow().contains_key(&ws.id) {
            continue;
        }
        if sys::demo_mode() {
            let (c, t) = match ws.protocol {
                Protocol::Rustdesk => ("online", "Ready · via RustDesk"),
                Protocol::Moonlight => ("offline", "Asleep or offline"),
                _ => ("online", "Online · 24 ms"),
            };
            update_status(state, &ws.id, c, t);
            continue;
        }
        if ws.protocol == Protocol::Rustdesk && ws.host.chars().all(|c| c.is_ascii_digit() || c == ' ') {
            update_status(state, &ws.id, "online", "Ready · via RustDesk");
            continue;
        }
        let s = state.clone();
        glib::spawn_future_local(async move {
            let host = ws.host.clone();
            let port = ws.port_or_default();
            let r = gio::spawn_blocking(move || sys::check_reachable(&host, port))
                .await
                .unwrap_or(Reach::Unknown);
            if s.running.borrow().contains_key(&ws.id) {
                return;
            }
            match r {
                Reach::Online(ms) => update_status(&s, &ws.id, "online", &format!("Online · {ms} ms")),
                Reach::Offline(why) => update_status(&s, &ws.id, "offline", &why),
                Reach::Unknown => update_status(&s, &ws.id, "unknown", "No address set"),
            }
        });
    }
}

pub fn refresh_status(state: &Rc<App>) {
    let now = glib::DateTime::now_local().ok();
    if let Some(n) = &now {
        state
            .clock
            .set_text(&n.format("%H:%M").map(|s| s.to_string()).unwrap_or_default());
        state
            .date
            .set_text(&n.format("%A %-d %B").map(|s| s.to_string()).unwrap_or_default());
    }
    match sys::network_summary() {
        Some(n) => {
            state.net_icon.set_icon_name(Some(if n == "Ethernet" {
                "network-wired-symbolic"
            } else {
                "network-wireless-signal-excellent-symbolic"
            }));
            state.net_label.set_text(&n);
        }
        None => {
            state.net_icon.set_icon_name(Some("network-wireless-offline-symbolic"));
            state.net_label.set_text("Not connected");
        }
    }
    let vpn = sys::vpn_list().into_iter().find(|v| v.active);
    let ts = sys::tailscale_status().unwrap_or(false);
    let vpn_text = match (vpn, ts) {
        (Some(v), _) => Some(v.name),
        (None, true) => Some("Tailscale".to_string()),
        _ => None,
    };
    state.vpn_icon.set_visible(vpn_text.is_some());
    state.vpn_label.set_visible(vpn_text.is_some());
    state.vpn_label.set_text(&vpn_text.unwrap_or_default());

    let b = sys::battery();
    state.batt_icon.set_visible(b.present);
    state.batt_icon.set_icon_name(Some(sys::battery_icon(&b)));
    state.batt_label.set_text(&if b.present {
        format!("{}%", b.percent)
    } else {
        String::new()
    });
}

fn refresh_sessions(state: &Rc<App>) {
    while let Some(c) = state.sessions_box.first_child() {
        state.sessions_box.remove(&c);
    }
    let running = state.running.borrow();
    state.sessions_section.set_visible(!running.is_empty());
    let list = state.workspaces.borrow();
    for (id, r) in running.iter() {
        let Some(ws) = list.iter().find(|w| &w.id == id) else { continue };
        let pill = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        pill.add_css_class("session-pill");
        let go = gtk::Button::builder().css_classes(["flat"]).build();
        let inner = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let dot = gtk::Label::new(Some("●"));
        dot.add_css_class("status-dot");
        dot.add_css_class("connected");
        inner.append(&dot);
        inner.append(&gtk::Label::new(Some(&ws.name)));
        go.set_child(Some(&inner));
        go.set_tooltip_text(Some("Switch to this session"));
        let n = r.ws_num;
        go.connect_clicked(move |_| sys::go_workspace(n));
        let close = gtk::Button::builder()
            .icon_name("window-close-symbolic")
            .css_classes(["flat", "circular"])
            .tooltip_text("Disconnect")
            .build();
        let r2 = r.clone();
        close.connect_clicked(move |_| {
            r2.user_stop.set(true);
            let pid = r2.pid.load(Ordering::SeqCst);
            if pid != 0 {
                session::stop(pid);
            }
        });
        pill.append(&go);
        pill.append(&close);
        state.sessions_box.append(&pill);
    }
}

fn apply_keyboard_for(ws: &Workspace) {
    let s = config::load_settings();
    // On macOS hosts ⌘ must stay ⌘; elsewhere optionally make it Ctrl.
    let mac_like = matches!(ws.protocol, Protocol::Rustdesk | Protocol::Vnc);
    let opts = if s.cmd_as_ctrl && !mac_like {
        "altwin:ctrl_win"
    } else {
        ""
    };
    sys::sway(&format!("input type:keyboard xkb_options \"{opts}\""));
}

pub fn connect(state: &Rc<App>, id: &str) {
    connect_attempt(state, id, 0);
}

fn connect_attempt(state: &Rc<App>, id: &str, attempt: u32) {
    if let Some(r) = state.running.borrow().get(id) {
        sys::go_workspace(r.ws_num);
        return;
    }
    let Some(ws) = state.workspaces.borrow().iter().find(|w| w.id == id).cloned() else {
        return;
    };
    if ws.host.trim().is_empty() {
        state.toast(&format!("{} has no address yet — edit it first", ws.name));
        return;
    }
    if sys::demo_mode() {
        state.toast(&format!("Connecting to {}…", ws.name));
        return;
    }
    let password = config::get_secret(&ws.id);
    let spec = session::launch_spec(&ws, password.as_deref());
    let ws_num = state.next_ws.get();
    state.next_ws.set(ws_num + 1);
    let running = Rc::new(Running {
        pid: Arc::new(AtomicU32::new(0)),
        ws_num,
        user_stop: Cell::new(false),
    });
    state.running.borrow_mut().insert(ws.id.clone(), running.clone());
    update_status(state, &ws.id, "connected", "Connected");
    refresh_sessions(state);
    if attempt == 0 {
        state.toast(&format!("Connecting to {}…", ws.name));
    }
    apply_keyboard_for(&ws);
    sys::go_workspace(ws_num);

    let s = state.clone();
    glib::spawn_future_local(async move {
        let pid = running.pid.clone();
        let result = gio::spawn_blocking(move || {
            session::run_blocking(spec, |p| pid.store(p, Ordering::SeqCst))
        })
        .await;
        s.running.borrow_mut().remove(&ws.id);
        refresh_sessions(&s);
        sys::go_workspace(sys::HOME_WS);
        update_status(&s, &ws.id, "unknown", "Checking…");
        let user_stop = running.user_stop.get();
        match result {
            Ok(Ok(exit)) => {
                if user_stop || exit.success {
                    s.toast(&format!("Disconnected from {}", ws.name));
                } else if exit.seconds > 20 && attempt < 5 && ws.protocol != Protocol::Rdp {
                    // The session was up and then dropped: reconnect with back-off.
                    // (FreeRDP reconnects RDP sessions by itself.)
                    let delay = [2u32, 4, 8, 15, 30][attempt as usize];
                    s.toast(&format!("Lost {} — reconnecting in {delay} s…", ws.name));
                    glib::timeout_future_seconds(delay).await;
                    connect_attempt(&s, &ws.id, attempt + 1);
                    return;
                } else {
                    s.toast(&session::friendly_error(&ws, &exit));
                }
            }
            Ok(Err(e)) => s.toast(&e),
            Err(_) => s.toast("The session ended unexpectedly"),
        }
        check_all(&s);
    });
}
