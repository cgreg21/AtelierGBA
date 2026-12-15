// Animation panel: a timeline of the selected node's clips, docked beside the inspector.
use super::*;
use animation::Edit;
use serde_json::json;

/// Playback and selection survive panel rebuilds, one per scene tab.
#[derive(Default)]
pub(super) struct Timeline {
    clip: RefCell<String>,
    cursor: Cell<usize>,
    /// Playhead in GBA frames, as counted by the ROM.
    at: Cell<f64>,
    playing: Cell<bool>,
    onion: Cell<bool>,
    last: Cell<i64>,
}
/// GBA refresh rate: 16.78 MHz / 280 896 cycles per frame.
const GBA_HZ: f64 = 16_777_216. / 280_896.;
const ANIMATED: [&str; 5] = [
    "Player2D",
    "ActionHero2D",
    "RpgParty",
    "Platformer2D",
    "AnimatedSprite2D",
];

fn paint(c: &gtk::cairo::Context, p: &Value, asset: &str, x: f64, y: f64, scale: f64, alpha: f64) {
    let Some(img) = crate::sprites::image(&p["sprite"][asset]) else {
        return;
    };
    // Les grands sprites gardent leurs proportions dans une case de 16.
    let extent=scale*16.;
    let scale=extent/img.w.max(img.h) as f64;
    let x=x+(extent-img.w as f64*scale)/2.;
    let y=y+(extent-img.h as f64*scale)/2.;
    for (i, pixel) in img.px.iter().enumerate() {
        let index = *pixel as usize;
        if index == 0 || index >= COLORS.len() {
            continue;
        }
        let rgb = COLORS[index];
        let channel = |s: u32| ((rgb >> s) & 255) as f64 / 255.;
        c.set_source_rgba(channel(16), channel(8), channel(0), alpha);
        c.rectangle(
            x + (i % img.w) as f64 * scale,
            y + (i / img.w) as f64 * scale,
            scale,
            scale,
        );
        let _ = c.fill();
    }
}
fn seconds(frames: usize) -> String {
    format!("{:.2} s", frames as f64 / GBA_HZ).replace('.', ",")
}
impl World {
    pub(super) fn composer(self:&Rc<Self>,bar:&gtk::Box){
        let button=gtk::Button::with_label("Animer…");
        button.set_tooltip_text(Some("Créer une animation à partir des sprites du projet"));
        let w=self.clone();
        button.connect_clicked(move|b|{
            let node=w.selected.borrow().clone();
            let project=w.st.data.borrow();
            let original=project["scene"][&w.name][&node].clone();
            let win=gtk::Window::builder().title(format!("Animation · {node}")).modal(true).default_width(620).default_height(490).build();
            if let Some(parent)=b.root().and_downcast::<gtk::Window>(){win.set_transient_for(Some(&parent));}
            let body=col(10);
            body.set_margin_start(14);body.set_margin_end(14);body.set_margin_top(14);body.set_margin_bottom(14);
            let name=gtk::Entry::builder().placeholder_text("Nom de l’animation").max_length(24).hexpand(true).build();
            let duration=gtk::SpinButton::with_range(1.,3600.,1.);duration.set_value(6.);
            let looping=gtk::CheckButton::with_label("Boucle");looping.set_active(true);
            let top=row(8);top.append(&name);top.append(&duration);top.append(&label("trames / image","muted"));top.append(&looping);body.append(&top);
            let search=gtk::SearchEntry::builder().placeholder_text("Filtrer les sprites").build();body.append(&search);
            let grid=gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).max_children_per_line(6).min_children_per_line(1).valign(gtk::Align::Start).build();
            let selected=Rc::new(RefCell::new(Vec::<String>::new()));
            let list=label("Cliquez sur les sprites dans l’ordre de lecture.","hint");list.set_wrap(true);list.set_max_width_chars(66);
            let update:Rc<dyn Fn()>={
                let (s,l)=(selected.clone(),list.clone());
                Rc::new(move||{let items=s.borrow();l.set_text(&format!("{} / 16    {}",items.len(),items.join(" → ")));})
            };
            let size=crate::sprites::image(&project["sprite"][text(&original,"asset")]).map(|im|(im.w,im.h));
            for (asset,data) in project["sprite"].as_object().unwrap(){
                let Some(im)=crate::sprites::image(data) else{continue};
                if size.is_some_and(|s|s!=(im.w,im.h)){continue;}
                let thumb=gtk::DrawingArea::builder().content_width(64).content_height(64).build();
                let pixels=json!({"sprite":{"cell":data}});
                thumb.set_draw_func(move|_,c,w,h|paint(c,&pixels,"cell",(w-64) as f64/2.,(h-64) as f64/2.,4.,1.));
                let item=col(3);
                let caption=label(asset,"hint");caption.set_max_width_chars(11);caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
                item.append(&thumb);item.append(&caption);
                let add=gtk::Button::builder().child(&item).tooltip_text(asset).build();
                add.set_widget_name(asset);
                let (s,id,refresh)=(selected.clone(),asset.clone(),update.clone());
                add.connect_clicked(move |_|{
                    if s.borrow().len()<16{s.borrow_mut().push(id.clone());refresh();}
                });
                grid.insert(&add,-1);
            }
            let filter=search.clone();
            grid.set_filter_func(move|cell|cell.child().is_some_and(|c|c.widget_name().to_lowercase().contains(&filter.text().to_lowercase())));
            let weak=grid.downgrade();search.connect_search_changed(move |_|if let Some(g)=weak.upgrade(){g.invalidate_filter();});
            body.append(&gtk::ScrolledWindow::builder().child(&grid).vexpand(true).build());
            body.append(&list);
            let bottom=row(6);
            let undo=gtk::Button::with_label("Retirer la dernière");
            let (s,refresh)=(selected.clone(),update.clone());
            undo.connect_clicked(move |_|{s.borrow_mut().pop();refresh();});
            bottom.append(&undo);
            let clear=gtk::Button::with_label("Vider");
            let s=selected.clone();
            clear.connect_clicked(move |_|{s.borrow_mut().clear();update();});
            bottom.append(&clear);
            bottom.append(&grow());
            let create=gtk::Button::with_label(if original["type"]=="Sprite2D"{"Convertir et animer"}else{"Créer l’animation"});
            create.add_css_class("suggested-action");
            bottom.append(&create);
            let message=label("","muted");message.set_wrap(true);body.append(&message);body.append(&bottom);
            let (a,dialog)=(w.clone(),win.downgrade());
            create.connect_clicked(move |_|{
                if *a.selected.borrow()!=node||a.st.data.borrow()["scene"][&a.name][&node]!=original{message.set_text("Sélection modifiée · rouvrir l’éditeur");return;}
                let id=name.text().trim().to_owned();
                let result=animation::compose(&a.st.data.borrow(),&original,&id,&selected.borrow(),duration.value_as_int() as u32,looping.is_active());
                match result{
                    Err(e)=>message.set_text(&e),
                    Ok(next)=>{
                        a.history.checkpoint();
                        a.st.data.borrow_mut()["scene"][&a.name][&node]=next;
                        a.timeline.clip.replace(id);a.timeline.cursor.set(0);a.timeline.at.set(0.);
                        a.timeline.playing.set(false);
                        a.st.dirty();
                        if let Some(d)=dialog.upgrade(){d.close();}
                        a.refresh();a.st.show_panel(dock::ANIM);
                    }
                }
            });
            win.set_child(Some(&body));win.present();name.grab_focus();
        });
        bar.append(&button);
    }

    fn clip_value(&self) -> Value {
        let p = self.st.data.borrow();
        let v = &p["scene"][&self.name][&*self.selected.borrow()];
        v["animation"]["clips"][&*self.timeline.clip.borrow()].clone()
    }
    /// Store a new animation value as one undoable step, then rebuild the views.
    fn store_animation(self: &Rc<Self>, anim: Value) {
        self.set("animation", anim);
        self.refresh();
    }
    fn edit_clip(self: &Rc<Self>, edit: Edit) {
        let name = self.timeline.clip.borrow().clone();
        let mut anim = self.st.data.borrow()["scene"][&self.name][&*self.selected.borrow()]
            ["animation"]
            .clone();
        match animation::apply(&mut anim["clips"][&name], edit) {
            Ok(i) => {
                self.timeline.cursor.set(i);
                self.timeline.playing.set(false);
                self.timeline
                    .at
                    .set(animation::start(&anim["clips"][&name], i) as f64);
                self.store_animation(anim)
            }
            Err(e) => self.st.status.set_text(&e),
        }
    }
    /// Inspector shortcut: shows the clip in use and opens the Animation panel.
    pub(super) fn clip_editor(self: &Rc<Self>, v: &Value, bar: &gtk::Box) {
        let default = text(&v["animation"], "default");
        let open = gtk::Button::builder()
            .label(if default.is_empty() {
                "Animation…".to_string()
            } else {
                format!("{default} ▸")
            })
            .tooltip_text("Ouvrir le panneau Animation")
            .build();
        let st = self.st.clone();
        open.connect_clicked(move |_| st.show_panel(dock::ANIM));
        bar.append(&open);
    }
    pub(super) fn animation_panel(self: &Rc<Self>) {
        clear(&self.anim);
        let p = self.st.data.borrow();
        let sel = self.selected.borrow().clone();
        let v = &p["scene"][&self.name][&sel];
        let head = row(5);
        head.add_css_class("bar");
        head.append(&label(&sel, "strong"));
        self.anim.append(&head);
        if v["type"]=="Sprite2D"&&!v["instance"].is_string(){
            self.composer(&head);
            self.anim.append(&label("Créer une séquence convertit ce sprite en AnimatedSprite2D.","hint"));
            return;
        }
        if !ANIMATED.contains(&text(v, "type")) || v["instance"].is_string() {
            let hint = label(
                "Sélectionner un nœud Player2D, Platformer2D ou AnimatedSprite2D pour éditer ses animations.",
                "hint",
            );
            hint.set_wrap(true);
            hint.set_margin_top(12);
            self.anim.append(&hint);
            return;
        }
        let a = self.clone();
        self.history.buttons(&head, move || a.refresh());
        let anim = &v["animation"];
        let clips = anim["clips"].as_object();
        {
            let mut current = self.timeline.clip.borrow_mut();
            if clips.is_none_or(|c| !c.contains_key(current.as_str())) {
                *current = text(anim, "default").to_owned();
                self.timeline.cursor.set(0);
                self.timeline.at.set(0.);
            }
        }
        let choose = gtk::ComboBoxText::new();
        for name in clips.into_iter().flat_map(|c| c.keys()) {
            choose.append(Some(name), name);
        }
        choose.set_active_id(Some(&self.timeline.clip.borrow()));
        choose.set_tooltip_text(Some("Animation affichée"));
        let a = self.clone();
        choose.connect_changed(move |c| {
            if let Some(id) = c.active_id() {
                if *a.timeline.clip.borrow() != id.as_str() {
                    a.timeline.clip.replace(id.to_string());
                    a.timeline.cursor.set(0);
                    a.timeline.at.set(0.);
                    a.animation_panel();
                }
            }
        });
        head.append(&choose);
        self.new_clip_menu(&p, v, &head);
        self.composer(&head);
        let Some(clip) = clips.and_then(|c| c.get(&*self.timeline.clip.borrow())) else {
            let hint = label("Aucune animation · créer la première avec ＋", "hint");
            hint.set_margin_top(12);
            self.anim.append(&hint);
            return;
        };
        let clip_name = self.timeline.clip.borrow().clone();
        let remove = icon("user-trash-symbolic", "Supprimer cette animation");
        let a = self.clone();
        let name = clip_name.clone();
        remove.connect_clicked(move |_| {
            let mut anim =
                a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            let clips = anim["clips"].as_object_mut().unwrap();
            clips.shift_remove(&name);
            let next = clips.keys().next().cloned();
            if anim["default"] == name.as_str() {
                anim = match next {
                    Some(n) => {
                        anim["default"] = n.into();
                        anim
                    }
                    None => Value::Null,
                };
            }
            a.store_animation(anim)
        });
        head.append(&remove);
        head.append(&grow());
        let repeat = gtk::CheckButton::with_label("Boucle");
        repeat.set_active(clip["loop"] == true);
        let a = self.clone();
        let name = clip_name.clone();
        repeat.connect_toggled(move |b| {
            let mut anim =
                a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            anim["clips"][&name]["loop"] = b.is_active().into();
            a.store_animation(anim)
        });
        head.append(&repeat);
        let initial = gtk::CheckButton::with_label("Au démarrage");
        initial.set_active(anim["default"] == clip_name.as_str());
        initial.set_sensitive(!initial.is_active());
        let a = self.clone();
        let name = clip_name.clone();
        initial.connect_toggled(move |b| {
            if b.is_active() {
                let mut anim = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]
                    ["animation"]
                    .clone();
                anim["default"] = name.clone().into();
                a.store_animation(anim)
            }
        });
        head.append(&initial);
        self.transport(&p, clip);
    }
    fn new_clip_menu(self: &Rc<Self>, p: &Value, v: &Value, bar: &gtk::Box) {
        let menu = gtk::MenuButton::builder()
            .icon_name("list-add-symbolic")
            .tooltip_text("Nouvelle animation")
            .build();
        let popup = gtk::Popover::new();
        menu.set_popover(Some(&popup));
        let form = col(6);
        popup.set_child(Some(&form));
        let name = gtk::Entry::builder()
            .placeholder_text("Nom · ex. marche")
            .max_length(24)
            .build();
        form.append(&name);
        let copy = gtk::CheckButton::with_label("Copier l’animation affichée");
        copy.set_active(v["animation"]["clips"][&*self.timeline.clip.borrow()].is_object());
        copy.set_sensitive(copy.is_active());
        form.append(&copy);
        let create = gtk::Button::with_label("Créer");
        form.append(&create);
        let message = label("", "muted");
        form.append(&message);
        // A node without clips starts from its legacy sequence, or its sprite.
        let mut seed: Vec<_> = layers::frames(v)
            .iter()
            .filter(|n| !n.is_empty() && crate::sprites::valid(&p["sprite"][*n]))
            .map(|n| json!([n, v["frames"]]))
            .take(16)
            .collect();
        if seed.is_empty() {
            let asset = Some(text(v, "asset"))
                .filter(|a| crate::sprites::valid(&p["sprite"][*a]))
                .map(str::to_owned)
                .or_else(|| p["sprite"].as_object()?.keys().next().cloned());
            seed.extend(asset.map(|a| json!([a, v["frames"]])));
        }
        let a = self.clone();
        let pop = popup.downgrade();
        let submit = move || {
            let id = name.text().trim().to_owned();
            if !scene::id(&id) {
                message.set_text("Choisir un nom commençant par une lettre");
                return;
            }
            let mut anim =
                a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["animation"].clone();
            if !anim["clips"][&id].is_null() {
                message.set_text("Nom déjà utilisé");
                return;
            }
            let clip = if copy.is_active() {
                a.clip_value()
            } else if seed.is_empty() {
                message.set_text("Créer d’abord un sprite");
                return;
            } else {
                json!({"frames":seed.clone(),"loop":true})
            };
            if anim.is_null() {
                anim = json!({"default":id.clone(),"clips":{}});
            }
            anim["clips"][&id] = clip;
            a.timeline.clip.replace(id);
            a.timeline.cursor.set(0);
            a.timeline.at.set(0.);
            if let Some(p) = pop.upgrade() {
                p.popdown()
            }
            a.store_animation(anim)
        };
        let submit = Rc::new(submit);
        let s = submit.clone();
        create.connect_clicked(move |_| s());
        let entry = form.first_child().and_downcast::<gtk::Entry>().unwrap();
        entry.connect_activate(move |_| submit());
        bar.append(&menu);
    }
    fn transport(self: &Rc<Self>, p: &Value, clip: &Value) {
        let total = animation::total(clip).max(1);
        let looping = clip["loop"] == true;
        let frames = clip["frames"].as_array().cloned().unwrap_or_default();
        let cursor = self
            .timeline
            .cursor
            .get()
            .min(frames.len().saturating_sub(1));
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
            let tick = if looping {
                at % total
            } else {
                at.min(total - 1)
            };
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
    /// One thumbnail of the strip: click to select, drag onto another to move.
    fn frame_cell(
        self: &Rc<Self>,
        p: &Value,
        strip: &gtk::Box,
        i: usize,
        f: &Value,
    ) -> gtk::DrawingArea {
        let cell = col(2);
        let thumb = gtk::DrawingArea::builder()
            .content_width(40)
            .content_height(40)
            .build();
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
                w.timeline
                    .at
                    .set(animation::start(&w.clip_value(), i) as f64);
                w.animation_panel();
            }
        });
        thumb.add_controller(click);
        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        drag.connect_prepare(move |_, _, _| {
            Some(gdk::ContentProvider::for_value(&(i as u32).to_value()))
        });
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
    fn frame_tools(self: &Rc<Self>, p: &Value, side: &gtk::Box, frames: &[Value], cursor: usize) {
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
        let menu=gtk::MenuButton::builder().icon_name("view-more-symbolic").tooltip_text("Transformer la séquence").build();
        let popup=gtk::Popover::new();
        let form=col(4);
        for (i,title) in ["Appliquer cette durée à toutes les images","Inverser l’ordre","Créer un aller-retour"].iter().enumerate(){
            let button=gtk::Button::with_label(title);
            let (a,d,pop)=(self.clone(),duration.clone(),popup.downgrade());
            button.connect_clicked(move |_|{
                if let Some(pop)=pop.upgrade(){pop.popdown();}
                a.edit_clip(match i{0=>Edit::Uniform(d.value_as_int() as u32),1=>Edit::Reverse,_=>Edit::PingPong});
            });
            form.append(&button);
        }
        popup.set_child(Some(&form));menu.set_popover(Some(&popup));tools.append(&menu);
        tools.append(&label("trames", "muted"));
        let len = frames.len();
        for (name, tip, edit, enabled) in [
            (
                "go-previous-symbolic",
                "Déplacer vers la gauche",
                0,
                cursor > 0,
            ),
            (
                "go-next-symbolic",
                "Déplacer vers la droite",
                1,
                cursor + 1 < len,
            ),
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
                        assets
                            .active_id()
                            .map(|s| s.to_string())
                            .unwrap_or_default(),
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
    pub(super) fn animation_scenario(self: &Rc<Self>) {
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
