use super::*;

impl World {
    pub(in crate::world) fn wire_view(self: &Rc<Self>) {
        let a = self.clone();
        self.fit.set_tooltip_text(Some(
            "Cadrer l’écran GBA à 100 % · Molette pour zoomer · Bouton central ou mode vue (G) pour déplacer la vue · F centre sur la sélection",
        ));
        self.fit.connect_clicked(move |_| a.frame_camera());
        let pointer = Rc::new(Cell::new((0., 0.)));
        let motion = gtk::EventControllerMotion::new();
        let pos = pointer.clone();
        motion.connect_motion(move |_, x, y| pos.set((x, y)));
        self.canvas.add_controller(motion);
        let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        let a = self.clone();
        let action = Rc::new(RefCell::new(None));
        let current = action.clone();
        scroll.connect_scroll(move |_, _, dy| {
            if current.borrow().is_none() {
                let mut v = a.view.get();
                v.zoom_at(a.transform().scene(pointer.get()), 1.25f64.powf(-dy));
                a.view_to(v);
            }
            glib::Propagation::Stop
        });
        self.canvas.add_controller(scroll);
        let drag = gtk::GestureDrag::builder().button(0).build();
        let start = Rc::new(Cell::new((0., 0.)));
        let anchor = start.clone();
        let start2 = start.clone();
        let state = action.clone();
        let a = self.clone();
        drag.connect_drag_begin(move |g, x, y| {
            state.take();
            anchor.set((x, y));
            let btn = g.current_button();
            a.canvas.grab_focus();
            if btn == 2 || (btn == 1 && a.pan_mode.get()) {
                state.replace(Some(Action::Pan(a.view.get().pan)));
                return;
            }
            let point = a.transform().scene((x, y));
            let map = a.st.data.borrow()["scene"][&a.name][&*a.selected.borrow()]["type"] == "TileMap";
            if btn == 1 {
                // Règles et guides, puis outils Tourner et Échelle.
                let ruler = a.snap.rulers.get() && (x < gizmo::RULER || y < gizmo::RULER);
                if !map || ruler {
                    let hit = pick(&a.hits.borrow(), point.0, point.1).map(str::to_owned);
                    if let Some(g) = a.grab((x, y), point, hit.as_deref()) {
                        state.replace(Some(Action::Grab(g)));
                        return;
                    }
                }
            }
            if map {
                if btn == 1 || btn == 3 {
                    a.stroke(x, y, btn == 3, true);
                    state.replace(Some(Action::Paint(btn == 3)));
                }
                return;
            }
            if btn != 1 {
                return;
            }
            let shift = g.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
            let hit = pick(&a.hits.borrow(), point.0, point.1).map(str::to_owned);
            if !shift {
                match &hit {
                    // Mode Déplacer : glisser dans le vide déplace aussi la sélection.
                    None if a.tool.get() == gizmo::MOVE => {}
                    None => {
                        state.replace(Some(Action::Box));
                        return;
                    }
                    Some(n) => {
                        if !a.selection().contains(n) {
                            a.select_group(vec![n.clone()]);
                        }
                    }
                }
            }
            let items = movable(&a.st.data.borrow()["scene"][&a.name], &a.selection());
            state.replace(Some(Action::Move {
                items,
                shift,
                hit,
                changed: false,
            }));
        });
        let state = action.clone();
        let a = self.clone();
        drag.connect_drag_update(move |g, dx, dy| {
            let mods = g.current_event_state();
            let t = a.transform();
            let (x, y) = start.get();
            let end = (x + dx, y + dy);
            let mut state = state.borrow_mut();
            let Some(op) = state.as_mut() else { return };
            match op {
                Action::Grab(grab) => a.drag_grab(
                    grab,
                    t.scene(end),
                    end,
                    mods.contains(gdk::ModifierType::SHIFT_MASK),
                    mods.contains(gdk::ModifierType::CONTROL_MASK),
                ),
                Action::Pan((px, py)) => {
                    let mut v = a.view.get();
                    v.pan = (*px + dx / t.scale, *py + dy / t.scale);
                    a.view_to(v);
                }
                Action::Paint(erase) => {
                    a.stroke(end.0, end.1, *erase, false);
                }
                Action::Box => {
                    a.marquee.set(Some((t.scene((x, y)), t.scene(end))));
                    a.canvas.queue_draw();
                }
                Action::Move { items, changed, .. } => {
                    if items.is_empty() {
                        a.st.status.set_text("Position verrouillée");
                        return;
                    }
                    if !*changed && dx.hypot(dy) < 3. {
                        return;
                    }
                    let (mut mx, mut my) = delta(
                        items,
                        (dx / t.scale, dy / t.scale),
                        a.grid.get(),
                        layers::dimensions(&a.st.data.borrow()["scene"][&a.name]),
                    );
                    // Aimantation aux guides : la position du premier nœud dans le monde.
                    {
                        let (ox, oy) = {
                            let data = a.st.data.borrow();
                            let nodes = &data["scene"][&a.name];
                            let sum = |k: &str| {
                                ancestors(nodes, &items[0].n)
                                    .iter()
                                    .map(|p| nodes[*p][k].as_f64().unwrap_or(0.))
                                    .sum::<f64>()
                            };
                            (sum("x"), sum("y"))
                        };
                        let (px, py) = ((items[0].x + mx) as f64 + ox, (items[0].y + my) as f64 + oy);
                        let (gx, gy) = a.snap_to_guides((px, py));
                        if let Some(g) = gx {
                            mx = (g - ox).round() as i64 - items[0].x;
                        }
                        if let Some(g) = gy {
                            my = (g - oy).round() as i64 - items[0].y;
                        }
                    }
                    if !*changed {
                        if (mx, my) == (0, 0) {
                            return;
                        }
                        a.history.checkpoint();
                        *changed = true;
                    }
                    let mut data = a.st.data.borrow_mut();
                    let nodes = &mut data["scene"][&a.name];
                    for i in items.iter() {
                        nodes[&i.n]["x"] = (i.x + mx).into();
                        nodes[&i.n]["y"] = (i.y + my).into();
                    }
                    a.st.dirty();
                    a.canvas.queue_draw();
                }
            }
        });
        let a = self.clone();
        drag.connect_drag_end(move |_, dx, dy| {
            let op = action.take();
            let (sx, sy) = start2.get();
            match op {
                Some(Action::Grab(g)) => {
                    a.end_grab(g, (sx + dx, sy + dy));
                }
                Some(Action::Paint(erase)) => a.finish_tile(erase),
                Some(Action::Box) => {
                    if let Some((p, q)) = a.marquee.take() {
                        let ids = region(&a.hits.borrow(), p, q);
                        if !ids.is_empty() {
                            a.select_group(ids);
                            return;
                        }
                    }
                    a.others.borrow_mut().clear();
                }
                Some(Action::Move {
                    shift,
                    hit: Some(n),
                    changed: false,
                    ..
                }) if dx.hypot(dy) < 3. => {
                    let mut ids = a.selection();
                    if !shift {
                        ids = vec![n];
                    } else if ids.len() == 1
                        && text(&a.st.data.borrow()["scene"][&a.name][&ids[0]], "parent").is_empty()
                    {
                        ids = vec![n];
                    } else if ids.contains(&n) {
                        if ids.len() > 1 {
                            ids.retain(|i| *i != n);
                        }
                    } else {
                        ids.insert(0, n);
                    }
                    a.select_group(ids);
                    return;
                }
                Some(Action::Pan(_)) | None => return,
                _ => {}
            }
            a.refresh();
        });
        self.canvas.add_controller(drag);
        self.canvas.set_cursor_from_name(Some("crosshair"));
    }
}
