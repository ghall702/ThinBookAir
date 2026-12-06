//! Add / edit workspace dialog.

use crate::config::{self, Protocol, Workspace, COLORS, ICONS};
use crate::window::{self, App};
use adw::prelude::*;
use std::rc::Rc;

const SCALES: [u32; 4] = [100, 140, 180, 200];

pub fn open(state: &Rc<App>, existing: Option<Workspace>) {
    let is_new = existing.is_none();
    let ws = existing.unwrap_or_default();
    let had_secret = config::get_secret(&ws.id).is_some();

    // ---------------- workspace group
    let name = adw::EntryRow::builder().title("Name").text(&ws.name).build();
    let icon = adw::ComboRow::builder()
        .title("Icon")
        .model(&gtk::StringList::new(&ICONS.map(|(_, _, l)| l)))
        .selected(ICONS.iter().position(|(k, _, _)| *k == ws.icon).unwrap_or(0) as u32)
        .build();
    let color = adw::ComboRow::builder()
        .title("Colour")
        .model(&gtk::StringList::new(&COLORS.map(|(_, l)| l)))
        .selected(COLORS.iter().position(|(k, _)| *k == ws.color).unwrap_or(0) as u32)
        .build();
    let g_ws = adw::PreferencesGroup::new();
    g_ws.add(&name);
    g_ws.add(&icon);
    g_ws.add(&color);

    // ---------------- connection group
    let protocol = adw::ComboRow::builder()
        .title("Connect with")
        .model(&gtk::StringList::new(&Protocol::ALL.map(|p| p.label())))
        .selected(ws.protocol.index())
        .build();
    let host = adw::EntryRow::builder().title("Address").text(&ws.host).build();
    let port = adw::EntryRow::builder()
        .title("Port")
        .text(if ws.port == 0 { String::new() } else { ws.port.to_string() })
        .input_purpose(gtk::InputPurpose::Digits)
        .build();
    let user = adw::EntryRow::builder().title("Username").text(&ws.username).build();
    let password = adw::PasswordEntryRow::builder()
        .title(if had_secret {
            "Password (saved — leave empty to keep)"
        } else {
            "Password"
        })
        .build();
    let domain = adw::EntryRow::builder().title("Domain (optional)").text(&ws.domain).build();
    let app = adw::EntryRow::builder().title("App to stream").text(&ws.app).build();
    let g_conn = adw::PreferencesGroup::builder().title("Connection").build();
    for r in [
        protocol.upcast_ref::<gtk::Widget>(),
        host.upcast_ref(),
        port.upcast_ref(),
        user.upcast_ref(),
        password.upcast_ref(),
        domain.upcast_ref(),
        app.upcast_ref(),
    ] {
        g_conn.add(r);
    }

    // ---------------- options group
    let autoconnect = adw::SwitchRow::builder()
        .title("Connect when the laptop starts")
        .active(ws.autoconnect)
        .build();
    let scale = adw::ComboRow::builder()
        .title("Remote scaling")
        .subtitle("200% matches the Retina display")
        .model(&gtk::StringList::new(&["100%", "140%", "180%", "200%"]))
        .selected(SCALES.iter().position(|s| *s == ws.scale).unwrap_or(3) as u32)
        .build();
    let audio = adw::SwitchRow::builder().title("Play remote sound here").active(ws.audio).build();
    let mic = adw::SwitchRow::builder().title("Use this microphone").active(ws.microphone).build();
    let clip = adw::SwitchRow::builder().title("Share clipboard").active(ws.clipboard).build();
    let files = adw::SwitchRow::builder()
        .title("Share files")
        .subtitle("The Shared folder appears as a drive on the remote computer")
        .active(ws.share_files)
        .build();
    let multimon = adw::SwitchRow::builder()
        .title("Use all monitors")
        .active(ws.multimon)
        .build();
    let persistent = adw::SwitchRow::builder()
        .title("Keep the session running on the server")
        .subtitle("Uses tmux, so work continues if the connection drops")
        .active(ws.persistent)
        .build();
    let extra = adw::EntryRow::builder()
        .title("Extra client options (advanced)")
        .text(&ws.extra_args)
        .build();
    let g_opt = adw::PreferencesGroup::builder().title("Options").build();
    for r in [
        autoconnect.upcast_ref::<gtk::Widget>(),
        scale.upcast_ref(),
        audio.upcast_ref(),
        mic.upcast_ref(),
        clip.upcast_ref(),
        files.upcast_ref(),
        multimon.upcast_ref(),
        persistent.upcast_ref(),
        extra.upcast_ref(),
    ] {
        g_opt.add(r);
    }

    let page = adw::PreferencesPage::new();
    page.add(&g_ws);
    page.add(&g_conn);
    page.add(&g_opt);

    // Show only what makes sense for the chosen protocol.
    let update_visibility = {
        let (host, port, user, password, domain, app) =
            (host.clone(), port.clone(), user.clone(), password.clone(), domain.clone(), app.clone());
        let (scale, audio, mic, clip, files, multimon, persistent) = (
            scale.clone(),
            audio.clone(),
            mic.clone(),
            clip.clone(),
            files.clone(),
            multimon.clone(),
            persistent.clone(),
        );
        let protocol_row = protocol.clone();
        let g_conn = g_conn.clone();
        move || {
            let p = Protocol::ALL[protocol_row.selected() as usize % Protocol::ALL.len()];
            g_conn.set_description(Some(p.description()));
            host.set_title(match p {
                Protocol::Rustdesk => "RustDesk ID or address",
                _ => "Address (name or IP)",
            });
            port.set_title(&format!("Port (empty = {})", p.default_port()));
            let rdp = p == Protocol::Rdp;
            port.set_visible(p != Protocol::Rustdesk);
            user.set_visible(matches!(p, Protocol::Rdp | Protocol::Vnc | Protocol::Ssh));
            password.set_visible(matches!(p, Protocol::Rdp | Protocol::Vnc));
            domain.set_visible(rdp);
            app.set_visible(p == Protocol::Moonlight);
            scale.set_visible(rdp || p == Protocol::Moonlight);
            audio.set_visible(rdp);
            mic.set_visible(rdp);
            clip.set_visible(rdp || p == Protocol::Vnc);
            files.set_visible(rdp);
            multimon.set_visible(rdp);
            persistent.set_visible(p == Protocol::Ssh);
        }
    };
    update_visibility();
    {
        let u = update_visibility.clone();
        protocol.connect_selected_notify(move |_| u());
    }

    // ---------------- delete
    if !is_new {
        let del = adw::ButtonRow::builder()
            .title("Delete Workspace")
            .css_classes(["destructive-action"])
            .build();
        let g_del = adw::PreferencesGroup::new();
        g_del.add(&del);
        page.add(&g_del);
        let s = state.clone();
        let id = ws.id.clone();
        let wsname = ws.name.clone();
        del.connect_activated(move |row| {
            let a = adw::AlertDialog::new(
                Some(&format!("Delete “{wsname}”?")),
                Some("Its saved password is deleted too. The remote computer isn't affected."),
            );
            a.add_response("cancel", "Cancel");
            a.add_response("delete", "Delete");
            a.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            let s2 = s.clone();
            let id2 = id.clone();
            let row = row.clone();
            a.connect_response(None, move |_, r| {
                if r != "delete" {
                    return;
                }
                s2.workspaces.borrow_mut().retain(|w| w.id != id2);
                let _ = config::save_workspaces(&s2.workspaces.borrow());
                let _ = config::set_secret(&id2, None);
                window::rebuild(&s2);
                if let Some(d) = row.ancestor(adw::Dialog::static_type()) {
                    d.downcast::<adw::Dialog>().unwrap().close();
                }
            });
            a.present(Some(&s.window));
        });
    }

    // ---------------- dialog chrome
    let cancel = gtk::Button::with_label("Cancel");
    let save = gtk::Button::builder()
        .label(if is_new { "Add" } else { "Save" })
        .css_classes(["suggested-action"])
        .build();
    let header = adw::HeaderBar::new();
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    header.pack_start(&cancel);
    header.pack_end(&save);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&page));

    let dialog = adw::Dialog::builder()
        .title(if is_new { "New Workspace" } else { "Edit Workspace" })
        .content_width(560)
        .content_height(760)
        .child(&view)
        .build();

    {
        let d = dialog.clone();
        cancel.connect_clicked(move |_| {
            d.close();
        });
    }
    {
        let d = dialog.clone();
        let s = state.clone();
        save.connect_clicked(move |_| {
            let mut w = ws.clone();
            w.protocol = Protocol::ALL[protocol.selected() as usize % Protocol::ALL.len()];
            w.host = host.text().trim().to_string();
            if w.host.is_empty() {
                s.toast("Add an address first");
                host.grab_focus();
                return;
            }
            w.name = name.text().trim().to_string();
            if w.name.is_empty() {
                w.name = w.host.clone();
            }
            w.icon = ICONS[icon.selected() as usize % ICONS.len()].0.to_string();
            w.color = COLORS[color.selected() as usize % COLORS.len()].0.to_string();
            w.port = port.text().trim().parse().unwrap_or(0);
            w.username = user.text().trim().to_string();
            w.domain = domain.text().trim().to_string();
            w.app = app.text().trim().to_string();
            w.autoconnect = autoconnect.is_active();
            w.scale = SCALES[scale.selected() as usize % SCALES.len()];
            w.audio = audio.is_active();
            w.microphone = mic.is_active();
            w.clipboard = clip.is_active();
            w.share_files = files.is_active();
            w.multimon = multimon.is_active();
            w.persistent = persistent.is_active();
            w.extra_args = extra.text().trim().to_string();

            let pw = password.text();
            if !pw.is_empty() {
                if let Err(e) = config::set_secret(&w.id, Some(pw.as_str())) {
                    s.toast(&format!("Couldn't save the password: {e}"));
                }
            }
            {
                let mut list = s.workspaces.borrow_mut();
                if w.autoconnect {
                    // Only one default workspace.
                    for o in list.iter_mut() {
                        o.autoconnect = false;
                    }
                }
                match list.iter_mut().find(|o| o.id == w.id) {
                    Some(o) => *o = w.clone(),
                    None => list.push(w.clone()),
                }
            }
            if let Err(e) = config::save_workspaces(&s.workspaces.borrow()) {
                s.toast(&format!("Couldn't save: {e}"));
            }
            window::rebuild(&s);
            window::check_all(&s);
            d.close();
        });
    }

    dialog.present(Some(&state.window));
}
