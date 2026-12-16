use super::*;

impl World {
    pub(super) fn transport(self: &Rc<Self>, p: &Value, clip: &Value) {
        let total = animation::total(clip).max(1);
        let looping = clip["loop"] == true;
        let frames = clip["frames"].as_array().cloned().unwrap_or_default();
        let cursor = self.timeline.cursor.get().min(frames.len().saturating_sub(1));
        self.timeline.cursor.set(cursor);
        let body = row(10);
        body.set_margin_start(8);
        body.set_margin_end(8);
        body.set_margin_top(6);
        let preview = gtk::DrawingArea::builder()
            .content_width(104)
            .content_height(104)
            .valign(gtk::Align::Start)
            .build();
        preview.set_tooltip_text(Some("Aperçu à 59,73 trames par seconde, comme sur GBA"));
        body.append(&preview);
        let side = col(4);
        side.set_hexpand(true);
        body.append(&side);
        let controls = row(4);
        let first = icon("media-skip-backward-symbolic", "Revenir au début");
        let back = icon("go-previous-symbolic", "Trame précédente");
        let play = icon(
            if self.timeline.playing.get() {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            },
            "Lire ou mettre en pause l’aperçu",
        );
        let next = icon("go-next-symbolic", "Trame suivante");
        let onion = gtk::ToggleButton::builder()
            .label("◐")
            .tooltip_text("Superposer l’image précédente")
            .active(self.timeline.onion.get())
            .build();
        let clock = label("", "muted");
        clock.set_xalign(0.);
        for b in [&first, &back, &play, &next] {
            controls.append(b);
        }
        controls.append(&onion);
        controls.append(&clock);
        side.append(&controls);
        let strip = row(4);
        let cells: Rc<Vec<gtk::DrawingArea>> = Rc::new(
            frames
                .iter()
                .enumerate()
                .map(|(i, f)| self.frame_cell(p, &strip, i, f))
                .collect(),
        );
        let scroller = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&strip)
            .build();
        side.append(&scroller);
        self.frame_tools(p, &side, &frames, cursor);
        self.anim.append(&body);

        // Playback: the playhead follows wall-clock time at the GBA rate, whatever the screen rate.
        let state = Rc::downgrade(self);
        let data = clip.clone();
        let sprites = json!({"sprite": p["sprite"].clone()});
        let shown = Rc::new(Cell::new(usize::MAX));
        let cells2 = cells.clone();
        let label_clock = clock.clone();
        let button = play.clone();
        let refresh_view = Rc::new(move |w: &World| {
            let at = w.timeline.at.get().floor() as usize;
            let index = animation::position(&data, at).unwrap_or(0);
            let tick = if looping { at % total } else { at.min(total - 1) };
            label_clock.set_text(&format!(
                "Image {}/{} · trame {}/{} · {} / {}",
                index + 1,
                data["frames"].as_array().map_or(0, Vec::len),
                tick + 1,
                total,
                seconds(tick),
                seconds(total)
            ));
            if shown.replace(index) != index {
                for c in cells2.iter() {
                    c.queue_draw()
                }
            }
            button.set_icon_name(if w.timeline.playing.get() {
                "media-playback-pause-symbolic"
            } else {
                "media-playback-start-symbolic"
            });
        });
        if let Some(w) = state.upgrade() {
            refresh_view(&w)
        }
        let data = clip.clone();
        let view = refresh_view;
        preview.set_draw_func(move |area, c, width, height| {
            let Some(w) = state.upgrade() else { return };
            let palette = theme::Palette::from(area);
            editor::color(c, palette.shade(0.));
            let _ = c.paint();
            let at = w.timeline.at.get().floor() as usize;
            let Some(index) = animation::position(&data, at) else {
                return;
            };
            let scale = ((width.min(height) - 8) / 16).max(1) as f64;
            let x = (width as f64 - 16. * scale) / 2.;
            let y = (height as f64 - 16. * scale) / 2.;
            let list = data["frames"].as_array().unwrap();
            if w.timeline.onion.get() && (index > 0 || looping) && list.len() > 1 {
                let prev = (index + list.len() - 1) % list.len();
                if let Some(name) = list[prev][0].as_str() {
                    paint(c, &sprites, name, x, y, scale, 0.3);
                }
            }
            if let Some(name) = list[index][0].as_str() {
                paint(c, &sprites, name, x, y, scale, 1.);
            }
        });
        let state = Rc::downgrade(self);
        let view2 = view.clone();
        preview.add_tick_callback(move |area, frame_clock| {
            let Some(w) = state.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let now = frame_clock.frame_time();
            let last = w.timeline.last.replace(now);
            if w.timeline.playing.get() && last > 0 && now > last {
                let mut at = w.timeline.at.get() + (now - last).min(100_000) as f64 * GBA_HZ * 1e-6;
                if looping {
                    at %= total as f64;
                } else if at >= total as f64 {
                    at = (total - 1) as f64;
                    w.timeline.playing.set(false);
                }
                w.timeline.at.set(at);
                if let Some(i) = animation::position(&w.clip_value(), at as usize) {
                    w.timeline.cursor.set(i);
                }
                view2(&w);
                area.queue_draw();
            }
            glib::ControlFlow::Continue
        });
        let step = |delta: i64| {
            let state = Rc::downgrade(self);
            let view = view.clone();
            let area = preview.clone();
            move |_: &gtk::Button| {
                let Some(w) = state.upgrade() else { return };
                w.timeline.playing.set(false);
                let at = w.timeline.at.get().floor() as i64;
                let at = if delta == 0 {
                    0
                } else if looping {
                    (at + delta).rem_euclid(total as i64)
                } else {
                    (at + delta).clamp(0, total as i64 - 1)
                };
                w.timeline.at.set(at as f64);
                if let Some(i) = animation::position(&w.clip_value(), at as usize) {
                    w.timeline.cursor.set(i);
                }
                view(&w);
                area.queue_draw();
            }
        };
        first.connect_clicked(step(0));
        back.connect_clicked(step(-1));
        next.connect_clicked(step(1));
        let state = Rc::downgrade(self);
        let view3 = view.clone();
        play.connect_clicked(move |_| {
            let Some(w) = state.upgrade() else { return };
            let on = !w.timeline.playing.get();
            if on && !looping && w.timeline.at.get() >= (total - 1) as f64 {
                w.timeline.at.set(0.);
            }
            w.timeline.playing.set(on);
            w.timeline.last.set(0);
            view3(&w);
        });
        let state = Rc::downgrade(self);
        let area = preview.clone();
        onion.connect_toggled(move |b| {
            if let Some(w) = state.upgrade() {
                w.timeline.onion.set(b.is_active());
                area.queue_draw();
            }
        });
    }
}
