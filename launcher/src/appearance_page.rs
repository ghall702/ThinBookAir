//! Settings → Appearance: Theme (Light / Dark / Auto), Colours, Images, Pride.

use crate::appearance::{self, COLORS, IMAGES, PRIDE};
use crate::config::{self, Settings};
use crate::window::App;
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

fn mini_screen(dark: bool) -> gtk::Box {
    let screen = gtk::Box::new(gtk::Orientation::Vertical, 0);
    screen.add_css_class("mini-screen");
    screen.add_css_class(if dark { "mini-dark" } else { "mini-light" });
    let head = gtk::Box::new(gtk::Orientation::Vertical, 4);
    head.add_css_class("mini-head");
    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("mini-dot");
    dot.set_halign(gtk::Align::Start);
    let pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    pill.add_css_class("mini-pill");
    pill.set_halign(gtk::Align::Start);
    head.append(&dot);
    head.append(&pill);
    screen.append(&head);
    for _ in 0..4 {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        row.add_css_class("mini-row");
        let d = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        d.add_css_class("mini-bullet");
        let l = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        l.add_css_class("mini-line");
        l.set_hexpand(true);
        row.append(&d);
        row.append(&l);
        screen.append(&row);
    }
    let fab = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    fab.add_css_class("mini-fab");
    fab.set_halign(gtk::Align::End);
    fab.set_valign(gtk::Align::End);
    fab.set_vexpand(true);
    screen.append(&fab);
    screen
}

fn theme_preview(kind: &str) -> gtk::Widget {
    let frame = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    frame.add_css_class("theme-preview");
    frame.set_overflow(gtk::Overflow::Hidden);
    frame.set_halign(gtk::Align::Center);
    match kind {
        "light" | "dark" => {
            let m = mini_screen(kind == "dark");
            m.add_css_class("mini-full");
            frame.append(&m);
        }
        _ => {
            // Half light, half dark — like Outlook's "System".
            let l = mini_screen(false);
            let d = mini_screen(true);
            l.add_css_class("mini-half");
            d.add_css_class("mini-half");
            frame.append(&l);
            frame.append(&d);
        }
    }
    frame.upcast()
}

type Marks = Rc<RefCell<Vec<(String, gtk::Image)>>>;

fn swatch(
    state: &Rc<App>,
    settings: &Rc<RefCell<Settings>>,
    marks: &Marks,
    palette_key: String,
    tooltip: &str,
    face: gtk::Widget,
) -> gtk::Widget {
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    check.add_css_class("swatch-check");
    check.set_pixel_size(22);
    check.set_halign(gtk::Align::Center);
    check.set_valign(gtk::Align::Center);
    check.set_visible(settings.borrow().palette == palette_key);
    let ov = gtk::Overlay::new();
    ov.set_child(Some(&face));
    ov.add_overlay(&check);
    face.set_halign(gtk::Align::Center);
    face.set_valign(gtk::Align::Center);
    let b = gtk::Button::builder()
        .child(&ov)
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .css_classes(["swatch-button", "flat", "circular"])
        .tooltip_text(tooltip)
        .build();
    b.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    marks.borrow_mut().push((palette_key.clone(), check));
    let s = state.clone();
    let st = settings.clone();
    let marks = marks.clone();
    b.connect_clicked(move |_| {
        st.borrow_mut().palette = palette_key.clone();
        let _ = config::save_settings(&st.borrow());
        appearance::apply(&st.borrow());
        appearance::decorate_window(&s.window, &st.borrow());
        for (k, img) in marks.borrow().iter() {
            img.set_visible(*k == palette_key);
        }
    });
    b.upcast()
}

fn swatch_row(items: Vec<gtk::Widget>) -> gtk::Widget {
    let fb = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(8)
        .min_children_per_line(3)
        .column_spacing(14)
        .row_spacing(14)
        .homogeneous(false)
        .build();
    for w in items {
        fb.insert(&w, -1);
    }
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.add_css_class("swatch-card");
    card.append(&fb);
    card.upcast()
}

pub fn page(state: &Rc<App>, settings: &Rc<RefCell<Settings>>) -> adw::PreferencesPage {
    let p = adw::PreferencesPage::builder()
        .title("Appearance")
        .name("Appearance")
        .icon_name("applications-graphics-symbolic")
        .build();

    // ---------------- Theme
    let g_theme = adw::PreferencesGroup::builder().title("Theme").build();
    let card = gtk::Box::new(gtk::Orientation::Horizontal, 36);
    card.add_css_class("card");
    card.add_css_class("theme-card");
    card.set_homogeneous(true);
    let mut group: Option<gtk::CheckButton> = None;
    for (key, label) in [("light", "Light"), ("dark", "Dark"), ("system", "Auto")] {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let preview_btn = gtk::Button::builder()
            .child(&theme_preview(key))
            .css_classes(["flat", "theme-preview-button"])
            .tooltip_text(if key == "system" {
                "Light by day, dark from 7 pm to 7 am"
            } else {
                label
            })
            .build();
        let name = gtk::Label::new(Some(label));
        let radio = gtk::CheckButton::builder()
            .halign(gtk::Align::Center)
            .active(settings.borrow().theme == key)
            .build();
        radio.update_property(&[gtk::accessible::Property::Label(label)]);
        if let Some(g) = &group {
            radio.set_group(Some(g));
        } else {
            group = Some(radio.clone());
        }
        {
            let r = radio.clone();
            preview_btn.connect_clicked(move |_| r.set_active(true));
        }
        {
            let st = settings.clone();
            let s = state.clone();
            radio.connect_toggled(move |r| {
                if r.is_active() {
                    st.borrow_mut().theme = key.to_string();
                    let _ = config::save_settings(&st.borrow());
                    appearance::apply(&st.borrow());
                    appearance::decorate_window(&s.window, &st.borrow());
                }
            });
        }
        col.append(&preview_btn);
        col.append(&name);
        col.append(&radio);
        card.append(&col);
    }
    g_theme.add(&card);
    p.add(&g_theme);

    let marks: Marks = Rc::new(RefCell::new(Vec::new()));

    // ---------------- Colours
    let g_col = adw::PreferencesGroup::builder().title("Colours").build();
    let items = COLORS
        .iter()
        .map(|(k, label, _)| {
            let face = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            face.add_css_class("swatch");
            face.add_css_class(&format!("sw-color-{k}"));
            swatch(state, settings, &marks, format!("color:{k}"), label, face.upcast())
        })
        .collect();
    g_col.add(&swatch_row(items));
    p.add(&g_col);

    // ---------------- Images
    let g_img = adw::PreferencesGroup::builder()
        .title("Images")
        .description("Shown behind your workspaces")
        .build();
    let items = IMAGES
        .iter()
        .map(|(k, label, _)| {
            let face = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            face.add_css_class("swatch");
            face.add_css_class(&format!("sw-image-{k}"));
            swatch(state, settings, &marks, format!("image:{k}"), label, face.upcast())
        })
        .collect();
    g_img.add(&swatch_row(items));
    p.add(&g_img);

    // ---------------- Pride
    let g_pride = adw::PreferencesGroup::builder().title("Pride").build();
    let items = PRIDE
        .iter()
        .map(|pr| {
            let face = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            face.add_css_class("swatch");
            face.add_css_class(&format!("sw-pride-{}", pr.key));
            swatch(state, settings, &marks, format!("pride:{}", pr.key), pr.label, face.upcast())
        })
        .collect();
    g_pride.add(&swatch_row(items));
    p.add(&g_pride);

    // Screenshots only: show the swatch rows instead of the top of the page.
    if std::env::var_os("THINBOOK_SCROLL").is_some() {
        let page = p.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            let mut w = page.first_child();
            while let Some(c) = w {
                if let Ok(sw) = c.clone().downcast::<gtk::ScrolledWindow>() {
                    let adj = sw.vadjustment();
                    adj.set_value(adj.upper() - adj.page_size());
                    break;
                }
                w = c.first_child();
            }
        });
    }
    p
}
