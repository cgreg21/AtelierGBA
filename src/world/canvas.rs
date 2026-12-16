use super::*;

impl World {
    pub(super) fn draw(&self, c: &gtk::cairo::Context, width: i32, height: i32) {
        // Vue infinie, comme Godot : le monde en coordonnées absolues, une grille sans
        // fin, les axes X et Y, l’origine, et le rectangle de l’écran GBA (la caméra).
        let t = self.view.get().transform(width as f64, height as f64);
        let s = t.scale;
        // Preserve the dark game backdrop and the native sprite palette.
        let palette = theme::Palette::from(&self.canvas);
        let accent = theme::mix(palette.accent, gdk::RGBA::WHITE, 0.28);
        editor::color(c, 0x15181f);
        let _ = c.paint();
        c.translate(t.origin.0, t.origin.1);
        c.scale(s, s);
        let (camx, camy) = self.camera();
        // Partie visible du monde.
        let (vx0, vy0) = t.scene((0., 0.));
        let (vx1, vy1) = t.scene((width as f64, height as f64));
        c.set_line_width(1. / s);
        let mut hits = self.hits.borrow_mut();
        hits.clear();
        let grid = if self.grid.get() == 1 { 16 } else { self.grid.get() };
        let p = self.st.data.borrow();
        let nodes = &p["scene"][&self.name];
        let sel = self.selected.borrow();
        self.cache_links(&p);
        let linked = self.linked.borrow();
        let nodes = linked.as_ref().map(|f| &f.nodes).unwrap_or(nodes);
        let fixed = matches!(
            text(&nodes[&*sel], "type"),
            "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar"
        );
        let offset = |axis: &str, scroll: f64| {
            let base = ancestors(nodes, &sel)
                .iter()
                .map(|n| nodes[*n][axis].as_f64().unwrap())
                .sum::<f64>();
            // L’interface est placée par rapport à la caméra, le reste dans le monde.
            (base + if fixed { scroll } else { 0. }).rem_euclid(grid as f64)
        };
        // La grille suit la position locale du nœud sélectionné, pour l’aimantation.
        let (ox, oy) = (offset("x", camx), offset("y", camy));
        // Un pas d’au moins 6 pixels à l’écran : il double quand on dézoome.
        let mut step = grid as f64;
        while step * s < 6. {
            step *= 2.;
        }
        let major = step * 8.;
        for (minor, color) in [(true, 0x1f242e), (false, 0x2a313e)] {
            editor::color(c, color);
            let every = if minor { step } else { major };
            let (bx, by) = if minor {
                (ox, oy)
            } else {
                (ox.rem_euclid(major), oy.rem_euclid(major))
            };
            let mut x = ((vx0 - bx) / every).floor() * every + bx;
            while x <= vx1 {
                c.move_to(x, vy0);
                c.line_to(x, vy1);
                x += every;
            }
            let mut y = ((vy0 - by) / every).floor() * every + by;
            while y <= vy1 {
                c.move_to(vx0, y);
                c.line_to(vx1, y);
                y += every;
            }
            let _ = c.stroke();
        }
        // Axes de Godot : X en rouge, Y en vert, qui se croisent à l’origine (0, 0).
        c.set_line_width(1.5 / s);
        editor::color(c, 0xc94a59);
        c.move_to(vx0, 0.);
        c.line_to(vx1, 0.);
        let _ = c.stroke();
        editor::color(c, 0x6cb04a);
        c.move_to(0., vy0);
        c.line_to(0., vy1);
        let _ = c.stroke();
        editor::color(c, 0xe8e8f0);
        c.arc(0., 0., 2.5 / s, 0., std::f64::consts::TAU);
        let _ = c.fill();
        c.set_line_width(1. / s);
        let mut names = order(nodes).unwrap();
        names.sort_by_key(|n| {
            if nodes[n]["type"] == "TileMap" {
                match text(&nodes[n], "layer") {
                    "fond" => 0,
                    "avant" => 3,
                    _ => 1,
                }
            } else {
                2
            }
        });
        for n in names {
            let v = &nodes[&n];
            let parents = ancestors(nodes, &n);
            if v["visible"] != true || parents.iter().any(|a| nodes[*a]["visible"] != true) {
                continue;
            }
            let coord = |f: &str| {
                v[f].as_f64().unwrap() + parents.iter().map(|a| nodes[*a][f].as_f64().unwrap()).sum::<f64>()
            };
            // L’interface (textes, boîtes, barres) reste collée à l’écran : elle suit
            // la caméra. Les autres nœuds sont placés dans le monde.
            let on_screen = matches!(text(v, "type"), "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar");
            let (x, y) = if on_screen {
                (coord("x") + camx, coord("y") + camy)
            } else {
                (coord("x"), coord("y"))
            };
            let mut bounds = None;
            if v["type"] == "Path2D" {
                bounds = Some((x, y, 6., 6.));
                if let Ok(path) = layers::path(v) {
                    editor::color(c, theme::rgb(accent));
                    c.move_to(x, y);
                    for (dx, dy) in path {
                        c.line_to(x + dx as f64, y + dy as f64);
                    }
                    c.close_path();
                    let _ = c.stroke();
                }
            }
            if matches!(text(v, "type"), "Portal2D" | "Marker2D" | "Area2D" | "StaticBody2D") {
                let r = v["radius"].as_f64().unwrap();
                bounds = Some((x, y, r, r));
            }
            let sprite = |name: &str, cx: f64, cy: f64| {
                if let Some(img) = crate::sprites::image(&p["sprite"][name]) {
                    let (hw, hh) = (img.w as f64 / 2., img.h as f64 / 2.);
                    for (i, &index) in img.px.iter().enumerate() {
                        if index != 0 {
                            editor::color(c, COLORS[index as usize]);
                            c.rectangle(cx - hw + (i % img.w) as f64, cy - hh + (i / img.w) as f64, 1.02, 1.02);
                            let _ = c.fill();
                        }
                    }
                }
            };
            if v["type"] == "TileMap" {
                let size = layers::dimensions(nodes);
                // Seules les tuiles visibles sont dessinées ; la carte commence en
                // haut à gauche, 120 × 80 pixels avant la position du nœud.
                let visible = |start: f64, end: f64, origin: f64, limit: usize| {
                    let first = ((start - origin) / 16.).floor().max(0.) as usize;
                    let last = (((end - origin) / 16.).ceil().max(0.) as usize).min(limit);
                    first.min(last)..last
                };
                let cols = visible(vx0, vx1, x - 120., size.0);
                let rows = visible(vy0, vy1, y - 80., size.1);
                for (tx, ty) in rows.clone().flat_map(|ty| cols.clone().map(move |tx| (tx, ty))) {
                    let i = layers::index(size, tx, ty);
                    let Some(tile) = v["tiles"][i].as_str().filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    let asset = tile.trim_start_matches(['!', '^']);
                    let solid = tile.starts_with('!');
                    let cx = x + tx as f64 * 16. - 112.;
                    let cy = y + ty as f64 * 16. - 72.;
                    sprite(asset, cx, cy);
                    if (*self.selected.borrow() == n || self.tiles.collisions.get())
                        && v["tiles"][i].as_str().unwrap().starts_with('^')
                    {
                        editor::color(c, 0x68f7ae);
                        c.rectangle(cx - 8., cy - 8., 16., 1.5);
                        let _ = c.fill();
                    }
                    if solid && (*self.selected.borrow() == n || self.tiles.collisions.get()) {
                        editor::color(c, 0xf79a6f);
                        c.rectangle(cx - 8., cy - 8., 16., 16.);
                        let _ = c.stroke();
                    }
                }
                if *self.selected.borrow() == n {
                    self.draw_selection(c, x, y);
                    editor::color(c, 0x414863);
                    for i in cols {
                        for j in rows.clone() {
                            c.rectangle(x - 120. + i as f64 * 16., y - 80. + j as f64 * 16., 16., 16.);
                        }
                    }
                    let _ = c.stroke();
                }
            } else if matches!(text(v, "type"), "Label" | "DialogBox" | "ChoiceMenu" | "HealthBar") {
                let t = format!(
                    "{}{}",
                    text(v, "text").split('|').next().unwrap_or(""),
                    if v["counter"] == true { " 0" } else { "" }
                );
                c.set_font_size(8.);
                editor::color(c, 0xffffff);
                if let Ok(ext) = c.text_extents(&t) {
                    bounds = Some((x, y, (ext.width() / 2.).max(5.), 5.));
                    c.move_to(x - ext.width() / 2., y + 3.);
                    let _ = c.show_text(&t);
                }
            } else if scene::asset(text(v, "type")) == Some("sprite") {
                let seq = layers::frames(v);
                let index = self.frame.get() / v["frames"].as_u64().unwrap() as usize % seq.len();
                let mut px = x;
                let mut py = y;
                if v["type"] == "Enemy2D" {
                    let travel = v["travel"].as_f64().unwrap_or(40.);
                    if travel > 0. {
                        let distance =
                            (self.frame.get() as f64 * v["speed"].as_f64().unwrap() + travel) % (4. * travel);
                        let d = travel - (distance - 2. * travel).abs();
                        if v["along_y"] == true {
                            py += d;
                            c.move_to(x, y - travel);
                            c.line_to(x, y + travel);
                        } else {
                            px += d;
                            c.move_to(x - travel, y);
                            c.line_to(x + travel, y);
                        }
                        if *self.selected.borrow() == n {
                            editor::color(c, 0xf580a3);
                            let _ = c.stroke();
                        } else {
                            c.new_path()
                        }
                    }
                }
                if v["type"] == "Particles2D" {
                    if *self.selected.borrow() == n {
                        let count = v["count"].as_i64().unwrap_or(6).clamp(2, 12);
                        let life = v["life"].as_u64().unwrap_or(18).clamp(4, 90);
                        let age = (self.frame.get() as u64 % (life + 15)) as f64;
                        if age < life as f64 {
                            for j in 0..count {
                                let angle = (j * 12 / count) as f64 * std::f64::consts::PI / 6.;
                                let dist = age * v["speed"].as_f64().unwrap();
                                sprite(
                                    seq[index],
                                    x + angle.cos() * dist,
                                    y + angle.sin() * dist + age * age / 24. - age,
                                );
                            }
                        }
                    }
                } else {
                    let anim = &v["animation"];
                    let current = animation::frame(&anim["clips"][text(anim, "default")], self.frame.get())
                        .unwrap_or(seq[index]);
                    let (hw, hh) = crate::sprites::image(&p["sprite"][current])
                        .map_or((8., 8.), |img| (img.w as f64 / 2., img.h as f64 / 2.));
                    // Rotation (sens horaire), échelle et miroirs, comme dans le jeu.
                    let tr = scene::transform_of(v);
                    if scene::transformable(text(v, "type")) && tr != scene::transform_of(&Value::Null) {
                        let (a, sx, sy) = (
                            (tr.rotation as f64).to_radians(),
                            tr.scale_x as f64 / 100.,
                            tr.scale_y as f64 / 100.,
                        );
                        let _ = c.save();
                        c.translate(px, py);
                        c.rotate(a);
                        c.scale(if tr.flip_h { -sx } else { sx }, if tr.flip_v { -sy } else { sy });
                        sprite(current, 0., 0.);
                        let _ = c.restore();
                        let (cos, sin) = (a.cos().abs(), a.sin().abs());
                        bounds = Some((px, py, hw * sx * cos + hh * sy * sin, hw * sx * sin + hh * sy * cos));
                    } else {
                        bounds = Some((px, py, hw, hh));
                        sprite(current, px, py)
                    }
                }
            }
            if let Some((cx, cy, w, h)) = bounds {
                let owner = linked.as_ref().and_then(|f| f.owners.get(&n)).unwrap_or(&n);
                hits.push(Hit {
                    name: owner.clone(),
                    x: cx,
                    y: cy,
                    w,
                    h,
                });
                if *self.selected.borrow() == *owner || self.others.borrow().contains(owner) {
                    editor::color(c, theme::rgb(accent));
                    c.rectangle(cx - w, cy - h, 2. * w, 2. * h);
                    let _ = c.stroke();
                    for dx in [-w, w] {
                        for dy in [-h, h] {
                            c.rectangle(cx + dx - 1., cy + dy - 1., 2., 2.);
                        }
                    }
                    let _ = c.fill();
                }
            }
            if matches!(text(v, "type"), "Marker2D" | "Portal2D" | "Area2D")
                || v["type"] == "StaticBody2D"
                || ((*self.selected.borrow() == n || self.tiles.collisions.get())
                    && matches!(
                        text(v, "type"),
                        "Player2D"
                            | "ActionHero2D"
                            | "RpgParty"
                            | "Platformer2D"
                            | "Sprite2D"
                            | "Node2D"
                            | "Enemy2D"
                            | "ActionEnemy2D"
                            | "Pickup2D"
                    ))
            {
                let r = v["radius"].as_f64().unwrap();
                editor::color(
                    c,
                    if *self.selected.borrow() == n {
                        theme::rgb(accent)
                    } else {
                        0xd780ce
                    },
                );
                c.rectangle(x - r, y - r, 2. * r, 2. * r);
                let _ = c.stroke();
            }
        }
        // Rectangle de caméra : ce que montre l’écran GBA de 240 × 160.
        c.set_line_width(1.5 / s);
        editor::color(c, 0xa77bf0);
        c.rectangle(camx - 120., camy - 80., 240., 160.);
        let _ = c.stroke();
        c.set_font_size(9. / s);
        c.move_to(camx - 120., camy - 80. - 4. / s);
        let _ = c.show_text("Écran GBA · 240 × 160");
        c.set_line_width(1. / s);
        if let Some(((x, y), (a, b))) = self.marquee.get() {
            c.rectangle(x, y, a - x, b - y);
            c.set_source_rgba(accent.red().into(), accent.green().into(), accent.blue().into(), 0.20);
            let _ = c.fill_preserve();
            c.set_line_width(1. / s);
            editor::color(c, theme::rgb(accent));
            let _ = c.stroke();
        }
        self.draw_overlay(c, t, width as f64, height as f64, &hits);
    }
}
