use super::*;

impl World {
    /// One thumbnail of the strip: click to select, drag onto another to move.
    pub(super) fn frame_cell(
        self: &Rc<Self>,
        p: &Value,
        strip: &gtk::Box,
        i: usize,
        f: &Value,
    ) -> gtk::DrawingArea {
        let cell = col(2);
        let thumb = gtk::DrawingArea::builder().content_width(40).content_height(40).build();
        let asset = f[0].as_str().unwrap_or("").to_owned();
        thumb.set_tooltip_text(Some(&format!("{asset} · {} trames", f[1])));
        let sprites = json!({"sprite": p["sprite"].clone()});
        let state = Rc::downgrade(self);
        thumb.set_draw_func(move |area, c, width, height| {
            let palette = theme::Palette::from(area);
            editor::color(c, palette.shade(0.06));
            let _ = c.paint();
            paint(c, &sprites, &asset, 4., 4., 2., 1.);
            let Some(w) = state.upgrade() else { return };
            let playing = animation::position(&w.clip_value(), w.timeline.at.get() as usize);
            let (selected, current) = (w.timeline.cursor.get() == i, playing == Some(i));
            if selected || current {
                c.set_source_rgba(0.35, 0.65, 1., if selected { 1. } else { 0.5 });
                c.set_line_width(if selected { 3. } else { 1.5 });
                c.rectangle(1., 1., width as f64 - 2., height as f64 - 2.);
                let _ = c.stroke();
            }
        });
        cell.append(&thumb);
        cell.append(&label(&format!("{} · {}", i + 1, f[1]), "muted"));
        let click = gtk::GestureClick::new();
        let state = Rc::downgrade(self);
        click.connect_released(move |_, _, _, _| {
            if let Some(w) = state.upgrade() {
                w.timeline.cursor.set(i);
                w.timeline.playing.set(false);
                w.timeline.at.set(animation::start(&w.clip_value(), i) as f64);
                w.animation_panel();
            }
        });
        thumb.add_controller(click);
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&(i as u32).to_value())));
        cell.add_controller(drag);
        let drop = gtk::DropTarget::new(u32::static_type(), gdk::DragAction::MOVE);
        let state = Rc::downgrade(self);
        drop.connect_drop(move |_, value, _, _| {
            let (Some(w), Ok(from)) = (state.upgrade(), value.get::<u32>()) else {
                return false;
            };
            if from as usize != i {
                glib::idle_add_local_once(move || w.edit_clip(Edit::Move(from as usize, i)));
            }
            true
        });
        cell.add_controller(drop);
        strip.append(&cell);
        thumb
    }
    /// Actions on the selected image.
    pub(super) fn frame_tools(self: &Rc<Self>, p: &Value, side: &gtk::Box, frames: &[Value], cursor: usize) {
        let tools = row(4);
        tools.set_margin_bottom(6);
        let current = &frames[cursor];
        tools.append(&label(&format!("Image {}", cursor + 1), "strong"));
        let assets = combo(
            p["sprite"].as_object().unwrap().keys().cloned(),
            current[0].as_str().unwrap_or(""),
        );
        assets.set_tooltip_text(Some("Sprite de l’image sélectionnée"));
        let a = self.clone();
        assets.connect_changed(move |b| {
            if let Some(id) = b.active_id() {
                if a.clip_value()["frames"][cursor][0] != id.as_str() {
                    a.edit_clip(Edit::Asset(cursor, id.to_string()))
                }
            }
        });
        tools.append(&assets);
        let duration = gtk::SpinButton::with_range(1., 3600., 1.);
        duration.set_value(current[1].as_f64().unwrap_or(8.));
        duration.set_tooltip_text(Some("Durée en trames de la GBA, environ 1/60 s chacune"));
        let a = self.clone();
        duration.connect_value_changed(move |s| {
            let d = s.value_as_int() as u32;
            if a.clip_value()["frames"][cursor][1] != d {
                a.edit_clip(Edit::Duration(cursor, d))
            }
        });
        tools.append(&duration);
        let menu = gtk::MenuButton::builder()
            .icon_name("view-more-symbolic")
            .tooltip_text("Transformer la séquence")
            .build();
        let popup = gtk::Popover::new();
        let form = col(4);
        for (i, title) in [
            "Appliquer cette durée à toutes les images",
            "Inverser l’ordre",
            "Créer un aller-retour",
        ]
        .iter()
        .enumerate()
        {
            let button = gtk::Button::with_label(title);
            let (a, d, pop) = (self.clone(), duration.clone(), popup.downgrade());
            button.connect_clicked(move |_| {
                if let Some(pop) = pop.upgrade() {
                    pop.popdown();
                }
                a.edit_clip(match i {
                    0 => Edit::Uniform(d.value_as_int() as u32),
                    1 => Edit::Reverse,
                    _ => Edit::PingPong,
                });
            });
            form.append(&button);
        }
        popup.set_child(Some(&form));
        menu.set_popover(Some(&popup));
        tools.append(&menu);
        tools.append(&label("trames", "muted"));
        let len = frames.len();
        for (name, tip, edit, enabled) in [
            ("go-previous-symbolic", "Déplacer vers la gauche", 0, cursor > 0),
            ("go-next-symbolic", "Déplacer vers la droite", 1, cursor + 1 < len),
            ("edit-copy-symbolic", "Dupliquer l’image", 2, len < 16),
            ("list-add-symbolic", "Ajouter une image après", 3, len < 16),
            ("user-trash-symbolic", "Supprimer l’image", 4, len > 1),
        ] {
            let b = icon(name, tip);
            b.set_sensitive(enabled);
            let a = self.clone();
            let assets = assets.clone();
            let duration = duration.clone();
            b.connect_clicked(move |_| {
                a.edit_clip(match edit {
                    0 => Edit::Move(cursor, cursor - 1),
                    1 => Edit::Move(cursor, cursor + 1),
                    2 => Edit::Duplicate(cursor),
                    3 => Edit::Insert(
                        cursor + 1,
                        assets.active_id().map(|s| s.to_string()).unwrap_or_default(),
                        duration.value_as_int() as u32,
                    ),
                    _ => Edit::Remove(cursor),
                })
            });
            tools.append(&b);
        }
        side.append(&tools);
    }
    /// Validation scenario for 1.1: edit the walk cycle, undo, redo, save.
    pub(in crate::world) fn animation_scenario(self: &Rc<Self>) {
        let show = |step: &str, w: &World| {
            eprintln!("animation {step} {}", w.clip_value()["frames"]);
        };
        self.timeline.clip.replace("marche".into());
        self.animation_panel();
        show("avant", self);
        self.edit_clip(Edit::Duration(0, 9));
        self.edit_clip(Edit::Duplicate(1));
        show("modifiee", self);
        self.history.restore(false);
        self.refresh();
        show("annulee", self);
        self.history.restore(true);
        self.refresh();
        show("retablie", self);
        eprintln!("enregistre {}", self.st.save());
    }
}
