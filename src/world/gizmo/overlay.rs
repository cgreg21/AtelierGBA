use super::*;

impl World {
    /// Règles, guides et poignées des outils, en pixels d’écran.
    pub(in crate::world) fn draw_overlay(
        &self,
        c: &gtk::cairo::Context,
        t: viewport::Transform,
        w: f64,
        h: f64,
        hits: &[Hit],
    ) {
        c.identity_matrix();
        // Un chemin laissé par le dessin de la scène relierait sinon les cercles.
        c.new_path();
        c.set_line_width(1.);
        let to_screen = |(x, y): (f64, f64)| (t.origin.0 + x * t.scale, t.origin.1 + y * t.scale);
        // Poignées de l’outil actif autour du nœud sélectionné.
        let tool = self.tool.get();
        if tool == ROTATE || tool == SCALE {
            let sel = self.selected.borrow().clone();
            if let Some(hit) = hits.iter().find(|h| h.name == sel) {
                let (cx, cy) = to_screen((hit.x, hit.y));
                let (r, angle) = {
                    let data = self.st.data.borrow();
                    let tr = scene::transform_of(&data["scene"][&self.name][&sel]);
                    (
                        (hit.w.max(hit.h) * t.scale + 14.).max(28.),
                        (tr.rotation as f64).to_radians(),
                    )
                };
                if tool == ROTATE {
                    editor::color(c, 0xf0c050);
                    c.new_sub_path();
                    c.arc(cx, cy, r, 0., std::f64::consts::TAU);
                    let _ = c.stroke();
                    c.move_to(cx, cy);
                    c.line_to(cx + r * angle.cos(), cy + r * angle.sin());
                    let _ = c.stroke();
                    c.new_sub_path();
                    c.arc(
                        cx + r * angle.cos(),
                        cy + r * angle.sin(),
                        4.,
                        0.,
                        std::f64::consts::TAU,
                    );
                    let _ = c.fill();
                } else {
                    for (color, dx, dy) in [(0xc94a59, 1., 0.), (0x6cb04a, 0., 1.)] {
                        editor::color(c, color);
                        let (ex, ey) = (
                            cx + dx * r * angle.cos() - dy * r * angle.sin(),
                            cy + dx * r * angle.sin() + dy * r * angle.cos(),
                        );
                        c.move_to(cx, cy);
                        c.line_to(ex, ey);
                        let _ = c.stroke();
                        c.rectangle(ex - 4., ey - 4., 8., 8.);
                        let _ = c.fill();
                    }
                }
            }
        }
        if !self.snap.rulers.get() {
            return;
        }
        // Guides : traits cyan sur toute la vue.
        let (xs, ys) = guides(&self.st.data.borrow()["scene"][&self.name]);
        c.set_source_rgba(0.35, 0.85, 0.95, 0.85);
        for x in &xs {
            let (sx, _) = to_screen((*x as f64, 0.));
            c.move_to(sx.round() + 0.5, RULER);
            c.line_to(sx.round() + 0.5, h);
        }
        for y in &ys {
            let (_, sy) = to_screen((0., *y as f64));
            c.move_to(RULER, sy.round() + 0.5);
            c.line_to(w, sy.round() + 0.5);
        }
        let _ = c.stroke();
        // Règles graduées en pixels du monde.
        c.set_source_rgba(0.09, 0.10, 0.13, 0.94);
        c.rectangle(0., 0., w, RULER);
        c.rectangle(0., RULER, RULER, h - RULER);
        let _ = c.fill();
        let major = ruler_step(t.scale);
        let minor = major / 4.;
        let (x0, y0) = t.scene((RULER, RULER));
        let (x1, y1) = t.scene((w, h));
        c.set_font_size(9.);
        let mut x = (x0 / minor).floor() * minor;
        while x <= x1 {
            let sx = to_screen((x, 0.)).0.round() + 0.5;
            let big = (x / major).round() * major == x;
            editor::color(c, if big { 0x9aa3b8 } else { 0x4c5466 });
            c.move_to(sx, if big { 2. } else { RULER - 5. });
            c.line_to(sx, RULER);
            let _ = c.stroke();
            if big && sx > RULER {
                c.move_to(sx + 2., 10.);
                let _ = c.show_text(&format!("{}", x as i64));
            }
            x += minor;
        }
        let mut y = (y0 / minor).floor() * minor;
        while y <= y1 {
            let sy = to_screen((0., y)).1.round() + 0.5;
            let big = (y / major).round() * major == y;
            editor::color(c, if big { 0x9aa3b8 } else { 0x4c5466 });
            c.move_to(if big { 2. } else { RULER - 5. }, sy);
            c.line_to(RULER, sy);
            let _ = c.stroke();
            if big && sy > RULER {
                let _ = c.save();
                c.move_to(10., sy - 2.);
                c.rotate(-std::f64::consts::FRAC_PI_2);
                let _ = c.show_text(&format!("{}", y as i64));
                let _ = c.restore();
            }
            y += minor;
        }
        // Repères des guides sur les règles.
        c.set_source_rgba(0.35, 0.85, 0.95, 1.);
        for gx in &xs {
            let sx = to_screen((*gx as f64, 0.)).0;
            c.rectangle(sx - 2., RULER - 6., 4., 6.);
        }
        for gy in &ys {
            let sy = to_screen((0., *gy as f64)).1;
            c.rectangle(RULER - 6., sy - 2., 6., 4.);
        }
        let _ = c.fill();
    }
    /// Menu « Aimantation » de la barre de la vue.
    pub(in crate::world) fn snap_menu(self: &Rc<Self>) -> gtk::MenuButton {
        let body = col(6);
        body.set_margin_start(8);
        body.set_margin_end(8);
        body.set_margin_top(8);
        body.set_margin_bottom(8);
        let rulers = gtk::CheckButton::with_label("Règles et guides");
        rulers.set_active(self.snap.rulers.get());
        let w = self.clone();
        rulers.connect_toggled(move |b| {
            w.snap.rulers.set(b.is_active());
            w.canvas.queue_draw();
        });
        body.append(&rulers);
        let magnet = gtk::CheckButton::with_label("Aimanter aux guides");
        magnet.set_active(self.snap.guides.get());
        let w = self.clone();
        magnet.connect_toggled(move |b| w.snap.guides.set(b.is_active()));
        body.append(&magnet);
        for (title, cell, choices, unit) in [
            ("Pas de rotation", 0, [1, 5, 15, 45], "°"),
            ("Pas d’échelle", 1, [1, 5, 10, 25], " %"),
        ] {
            let line = row(6);
            let caption = label(title, "muted");
            caption.set_hexpand(true);
            line.append(&caption);
            let combo = gtk::ComboBoxText::new();
            for v in choices {
                combo.append(
                    Some(&v.to_string()),
                    &if v == 1 {
                        "Libre".to_owned()
                    } else {
                        format!("{v}{unit}")
                    },
                );
            }
            let current = if cell == 0 {
                self.snap.rotation.get()
            } else {
                self.snap.scale.get()
            };
            combo.set_active_id(Some(&current.to_string()));
            let w = self.clone();
            combo.connect_changed(move |b| {
                if let Some(v) = b.active_id().and_then(|s| s.parse().ok()) {
                    if cell == 0 {
                        w.snap.rotation.set(v)
                    } else {
                        w.snap.scale.set(v)
                    }
                }
            });
            line.append(&combo);
            body.append(&line);
        }
        let clear = gtk::Button::with_label("Effacer les guides");
        let w = self.clone();
        clear.connect_clicked(move |_| {
            w.history.checkpoint();
            w.write_guides(&[], &[]);
        });
        body.append(&clear);
        body.append(&label(
            "Maj pendant le geste : sans aimantation. Ctrl en mode Échelle : un axe à la fois.",
            "hint",
        ));
        let pop = gtk::Popover::new();
        pop.set_child(Some(&body));
        let button = gtk::MenuButton::builder()
            .icon_name("view-grid-symbolic")
            .tooltip_text("Aimantation, règles et guides")
            .popover(&pop)
            .build();
        button
    }
}
