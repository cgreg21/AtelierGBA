use super::*;

impl Panel {
    pub(super) fn new(i: usize, child: &gtk::Widget) -> Self {
        let frame = gtk::Overlay::builder().hexpand(true).vexpand(true).build();
        let column = col(0);
        column.add_css_class("dock");
        frame.set_child(Some(&column));
        let bar = row(1);
        bar.add_css_class("dock-head");
        column.append(&bar);
        let handle = row(6);
        handle.set_hexpand(true);
        handle.set_cursor_from_name(Some("grab"));
        handle.set_tooltip_text(Some(
            "Glisser vers le bord d’un panneau pour l’ancrer ou au centre pour ajouter un onglet",
        ));
        let grip = gtk::Image::from_icon_name("list-drag-handle-symbolic");
        grip.add_css_class("muted");
        handle.append(&grip);
        let title = label(TITLES[i], "strong");
        title.set_ellipsize(gtk::pango::EllipsizeMode::End);
        handle.append(&title);
        bar.append(&handle);
        let detach = icon("window-new-symbolic", "Détacher dans une fenêtre");
        bar.append(&detach);
        let menu = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .tooltip_text("Ancrer ou masquer")
            .build();
        bar.append(&menu);
        let scroller = gtk::ScrolledWindow::builder()
            .child(child)
            .vexpand(true)
            .hexpand(true)
            .build();
        column.append(&scroller);
        let hint = label("", "drop-zone");
        hint.set_xalign(0.5);
        hint.set_can_target(false);
        hint.set_visible(false);
        frame.add_overlay(&hint);
        let side = icon(ICONS[i], TITLES[i]);
        Self {
            local: gtk::GestureDrag::new(),
            external: gtk::DragSource::builder().actions(gdk::DragAction::MOVE).build(),
            frame,
            bar,
            handle,
            hint,
            side,
            menu,
            detach,
        }
    }
    pub(super) fn preview(&self, side: Side) {
        use gtk::Align::*;
        self.hint.set_halign(match side {
            Side::Left => Start,
            Side::Right => End,
            _ => Fill,
        });
        self.hint.set_valign(match side {
            Side::Top => Start,
            Side::Bottom => End,
            _ => Fill,
        });
        self.hint.set_size_request(
            if matches!(side, Side::Left | Side::Right) {
                self.frame.width() / 2
            } else {
                -1
            },
            if matches!(side, Side::Top | Side::Bottom) {
                self.frame.height() / 2
            } else {
                -1
            },
        );
        self.hint.set_text(side.caption());
        self.hint.set_visible(true)
    }
}
