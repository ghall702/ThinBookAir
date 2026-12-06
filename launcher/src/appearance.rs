//! Appearance: light/dark/system, accent colours, background images and pride themes
//! (modelled on Outlook's Appearance → Theme screen).

use crate::config::Settings;
use adw::prelude::*;
use gtk::gdk;
use std::cell::RefCell;
use std::path::PathBuf;

/// (key, label, accent)
pub const COLORS: [(&str, &str, &str); 6] = [
    ("blue", "Blue", "#0a84ff"),
    ("purple", "Purple", "#a62df6"),
    ("pink", "Pink", "#ff3fa4"),
    ("orange", "Orange", "#ff5a2d"),
    ("red", "Red", "#ff1a5b"),
    ("green", "Green", "#2bbf8a"),
];

/// (key, label, accent that suits the picture)
pub const IMAGES: [(&str, &str, &str); 6] = [
    ("lake", "Mountain lake", "#3d8fd6"),
    ("dunes", "Dunes", "#d9734e"),
    ("summit", "Night summit", "#ff5a46"),
    ("canyon", "Glow", "#ff6a3d"),
    ("leaf", "Leaf", "#4fae3a"),
    ("dusk", "Dusk", "#b45f9a"),
];

pub struct Pride {
    pub key: &'static str,
    pub label: &'static str,
    pub stripes: &'static [&'static str],
    pub accent: &'static str,
}

pub const PRIDE: [Pride; 6] = [
    Pride {
        key: "pride",
        label: "Pride",
        stripes: &["#e40303", "#ff8c00", "#ffed00", "#008026", "#004dff", "#750787"],
        accent: "#8f3bd6",
    },
    Pride {
        key: "trans",
        label: "Trans",
        stripes: &["#5bcefa", "#f5a9b8", "#ffffff", "#f5a9b8", "#5bcefa"],
        accent: "#e0628a",
    },
    Pride {
        key: "lesbian",
        label: "Lesbian",
        stripes: &["#d52d00", "#ef7627", "#ff9a56", "#ffffff", "#d162a4", "#b55690", "#a30262"],
        accent: "#b55690",
    },
    Pride {
        key: "bisexual",
        label: "Bisexual",
        stripes: &["#d60270", "#d60270", "#9b4f96", "#0038a8", "#0038a8"],
        accent: "#9b4f96",
    },
    Pride {
        key: "nonbinary",
        label: "Non-binary",
        stripes: &["#fcf434", "#ffffff", "#9c59d1", "#2c2c2c"],
        accent: "#9c59d1",
    },
    Pride {
        key: "asexual",
        label: "Asexual",
        stripes: &["#000000", "#a3a3a3", "#ffffff", "#800080"],
        accent: "#800080",
    },
];

pub fn backgrounds_dir() -> PathBuf {
    if let Ok(d) = std::env::var("THINBOOK_BACKGROUNDS") {
        return PathBuf::from(d);
    }
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("../share/thinbook/backgrounds")))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from("/run/current-system/sw/share/thinbook/backgrounds"))
}

pub fn image_path(key: &str, thumb: bool) -> PathBuf {
    backgrounds_dir().join(if thumb {
        format!("{key}-thumb.png")
    } else {
        format!("{key}.png")
    })
}

/// A conic gradient of the flag's colours, for the round swatch.
pub fn pride_swatch_css(p: &Pride) -> String {
    let n = p.stripes.len();
    let stops: Vec<String> = p
        .stripes
        .iter()
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{c} {:.0}deg {:.0}deg",
                i as f64 * 360.0 / n as f64,
                (i + 1) as f64 * 360.0 / n as f64
            )
        })
        .collect();
    format!("conic-gradient(from 200deg, {})", stops.join(", "))
}

thread_local! {
    static PROVIDER: RefCell<Option<gtk::CssProvider>> = const { RefCell::new(None) };
}

fn hex_to_rgb(h: &str) -> (u8, u8, u8) {
    let h = h.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    (p(0), p(2), p(4))
}

/// Accent foreground text: dark on light accents, white otherwise.
fn accent_fg(hex: &str) -> &'static str {
    let (r, g, b) = hex_to_rgb(hex);
    let lum = 0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64;
    if lum > 170.0 {
        "rgba(0,0,0,0.85)"
    } else {
        "#ffffff"
    }
}

/// Which accent and backdrop the current palette means.
pub fn resolve(palette: &str) -> (String, Backdrop) {
    let (kind, key) = palette.split_once(':').unwrap_or(("color", "blue"));
    match kind {
        "image" => {
            let accent = IMAGES
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, _, a)| *a)
                .unwrap_or("#0a84ff");
            (accent.into(), Backdrop::Image(key.to_string()))
        }
        "pride" => match PRIDE.iter().find(|p| p.key == key) {
            Some(p) => (p.accent.into(), Backdrop::Pride(p)),
            None => ("#0a84ff".into(), Backdrop::None),
        },
        _ => {
            let accent = COLORS
                .iter()
                .find(|(k, _, _)| *k == key)
                .map(|(_, _, a)| *a)
                .unwrap_or("#0a84ff");
            (accent.into(), Backdrop::None)
        }
    }
}

pub enum Backdrop {
    None,
    Image(String),
    Pride(&'static Pride),
}

/// Apply theme + palette to the whole app (and remember it for the home window).
pub fn apply(s: &Settings) {
    let sm = adw::StyleManager::default();
    sm.set_color_scheme(match s.theme.as_str() {
        "light" => adw::ColorScheme::ForceLight,
        "dark" => adw::ColorScheme::ForceDark,
        _ => adw::ColorScheme::PreferLight,
    });
    if s.theme == "system" {
        // Follow the time of day when there's no desktop to ask: dark from 19:00 to 07:00.
        let h = gtk::glib::DateTime::now_local().map(|d| d.hour()).unwrap_or(12);
        sm.set_color_scheme(if !(7..19).contains(&h) {
            adw::ColorScheme::PreferDark
        } else {
            adw::ColorScheme::PreferLight
        });
    }

    let (accent, backdrop) = resolve(&s.palette);
    let fg = accent_fg(&accent);
    let mut css = format!(
        ":root {{ --accent-bg-color: {accent}; --accent-color: {accent}; --accent-fg-color: {fg}; }}\n\
         @define-color accent_bg_color {accent};\n@define-color accent_color {accent};\n@define-color accent_fg_color {fg};\n"
    );
    match &backdrop {
        Backdrop::None => {}
        Backdrop::Image(key) => {
            let path = image_path(key, false);
            css.push_str(&format!(
                "window.home {{ background-image: url(\"file://{}\"); background-size: cover; background-position: center; }}\n",
                path.display()
            ));
        }
        Backdrop::Pride(p) => {
            let stripes: Vec<String> = p
                .stripes
                .iter()
                .map(|c| {
                    let (r, g, b) = hex_to_rgb(c);
                    format!("rgba({r},{g},{b},0.32)")
                })
                .collect();
            css.push_str(&format!(
                "window.home {{ background-image: linear-gradient(160deg, {}); }}\n",
                stripes.join(", ")
            ));
        }
    }
    PROVIDER.with(|cell| {
        let mut cell = cell.borrow_mut();
        let provider = cell.get_or_insert_with(|| {
            let p = gtk::CssProvider::new();
            if let Some(d) = gdk::Display::default() {
                gtk::style_context_add_provider_for_display(
                    &d,
                    &p,
                    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 10,
                );
            }
            p
        });
        provider.load_from_string(&css);
    });
}

/// Classes on the home window that switch translucent cards / light text on and off.
pub fn decorate_window(w: &impl IsA<gtk::Widget>, s: &Settings) {
    let w = w.as_ref();
    let (_, backdrop) = resolve(&s.palette);
    w.add_css_class("home");
    for c in ["backdrop-image", "backdrop-pride"] {
        w.remove_css_class(c);
    }
    match backdrop {
        Backdrop::Image(_) => w.add_css_class("backdrop-image"),
        Backdrop::Pride(_) => w.add_css_class("backdrop-pride"),
        Backdrop::None => {}
    }
}

/// CSS classes for every swatch, generated once at startup.
pub fn swatch_css() -> String {
    let mut css = String::new();
    for (k, _, c) in COLORS {
        css.push_str(&format!(".sw-color-{k} {{ background: {c}; }}\n"));
    }
    for (k, _, _) in IMAGES {
        css.push_str(&format!(
            ".sw-image-{k} {{ background-image: url(\"file://{}\"); background-size: cover; background-position: center; }}\n",
            image_path(k, true).display()
        ));
    }
    for p in PRIDE.iter() {
        css.push_str(&format!(".sw-pride-{} {{ background-image: {}; }}\n", p.key, pride_swatch_css(p)));
    }
    css
}
