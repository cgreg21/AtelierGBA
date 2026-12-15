use gtk::{gdk::RGBA, prelude::*};

pub fn mix(a: RGBA, b: RGBA, f: f32) -> RGBA {
    let blend = |a: f32, b: f32| a + (b - a) * f;
    RGBA::new(
        blend(a.red(), b.red()),
        blend(a.green(), b.green()),
        blend(a.blue(), b.blue()),
        1.,
    )
}
pub fn rgb(c: RGBA) -> u32 {
    let byte = |x: f32| (x * 255.).round() as u32;
    (byte(c.red()) << 16) | (byte(c.green()) << 8) | byte(c.blue())
}

pub struct Palette {
    pub fg: RGBA,
    pub base: RGBA,
    pub accent: RGBA,
    pub success: RGBA,
    pub warning: RGBA,
}
impl Palette {
    pub fn from(widget: &impl IsA<gtk::Widget>) -> Self {
        let ctx = widget.style_context();
        let fg = ctx.color();
        let base = ctx.lookup_color("theme_base_color").unwrap_or_else(|| {
            if fg.green() > 0.5 {
                RGBA::BLACK
            } else {
                RGBA::WHITE
            }
        });
        let accent = ctx.lookup_color("theme_selected_bg_color").unwrap_or(fg);
        Self {
            fg,
            base,
            accent,
            success: ctx.lookup_color("success_color").unwrap_or(accent),
            warning: ctx.lookup_color("warning_color").unwrap_or(accent),
        }
    }
    pub fn shade(&self, f: f32) -> u32 {
        rgb(mix(self.base, self.fg, f))
    }
}
// Limit the high-priority layer to window surfaces. Native controls and
// selections must still be painted by the user's theme.
pub fn glass_switch() -> gtk::CheckButton {
    let provider = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
    );
    // Older GTK versions can render transparency but don't parse backdrop-filter.
    let probe = gtk::CssProvider::new();
    let supported = std::rc::Rc::new(std::cell::Cell::new(true));
    let flag = supported.clone();
    probe.connect_parsing_error(move |_, _, _| flag.set(false));
    probe.load_from_data("window { backdrop-filter: blur(18px); }");
    let filter = if supported.get() {
        "backdrop-filter: blur(18px);"
    } else {
        ""
    };
    let css = include_str!("glass.css").replace("/* backdrop */", filter);
    let toggle = gtk::CheckButton::with_label("Transparence et flou");
    toggle.set_tooltip_text(Some(
        "Flou selon les capacités du bureau · réglage propre à ce projet",
    ));
    let enabled = !matches!(
        std::fs::read_to_string(".atelier-apparence").as_deref(),
        Ok("opaque")
    );
    toggle.set_active(enabled);
    if enabled {
        provider.load_from_data(&css);
    }
    toggle.connect_toggled(move |button| {
        let on = button.is_active();
        provider.load_from_data(if on { &css } else { "" });
        if let Err(e) = std::fs::write(".atelier-apparence", if on { "verre" } else { "opaque" }) {
            button.set_tooltip_text(Some(&format!("Préférence non enregistrée · {e}")));
        }
    });
    toggle
}
