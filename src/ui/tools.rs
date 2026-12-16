use super::*;

struct Snapshot {
    value: Value,
    changes: refs::Changes,
}
pub struct History {
    studio: Rc<Studio>,
    group: &'static str,
    name: String,
    undo: RefCell<Vec<Snapshot>>,
    redo: RefCell<Vec<Snapshot>>,
}
impl History {
    pub fn new(st: &Rc<Studio>, group: &'static str, name: &str) -> Rc<Self> {
        Rc::new(Self {
            studio: st.clone(),
            group,
            name: name.into(),
            undo: RefCell::new(vec![]),
            redo: RefCell::new(vec![]),
        })
    }
    pub fn value(&self) -> Value {
        self.studio.data.borrow()[self.group][&self.name].clone()
    }
    pub fn replace(&self, v: Value) {
        self.studio.data.borrow_mut()[self.group][&self.name] = v;
        self.studio.dirty()
    }
    pub fn checkpoint(&self) {
        let now = self.value();
        let mut stack = self.undo.borrow_mut();
        if stack.last().is_some_and(|s| !s.changes.is_empty())
            || stack.last().map(|s| &s.value) != Some(&now)
            || (self.group == "scene"
                && stack.last().is_some_and(|prev| {
                    prev.value
                        .as_object()
                        .unwrap()
                        .keys()
                        .ne(now.as_object().unwrap().keys())
                }))
        {
            stack.push(Snapshot {
                value: now,
                changes: vec![],
            });
            if stack.len() > 50 {
                stack.remove(0);
            }
        }
        self.redo.borrow_mut().clear();
    }
    pub fn transaction(&self, nodes: Value, mut changes: refs::Changes) {
        self.checkpoint();
        self.studio.update_scripts(&changes);
        for c in &mut changes {
            std::mem::swap(&mut c.before, &mut c.after);
        }
        self.undo.borrow_mut().last_mut().unwrap().changes = changes;
        self.replace(nodes);
    }
    pub fn restore(&self, redo: bool) -> bool {
        let (src, dst) = if redo {
            (&self.redo, &self.undo)
        } else {
            (&self.undo, &self.redo)
        };
        let mut stack = src.borrow_mut();
        if let Some(v) = stack.last() {
            for c in &v.changes {
                if self.studio.data.borrow()["script"][&c.name] != c.before {
                    self.studio.status.set_text(&format!(
                        "{} modifié depuis · restaurer le script avant de poursuivre",
                        c.name
                    ));
                    return false;
                }
            }
        }
        if let Some(mut v) = stack.pop() {
            self.studio.update_scripts(&v.changes);
            for c in &mut v.changes {
                std::mem::swap(&mut c.before, &mut c.after);
            }
            dst.borrow_mut().push(Snapshot {
                value: self.value(),
                changes: v.changes,
            });
            self.replace(v.value);
            true
        } else {
            false
        }
    }
    pub fn buttons(self: &Rc<Self>, bar: &gtk::Box, refresh: impl Fn() + 'static) {
        let refresh = Rc::new(refresh);
        for (redo, name, tip) in [
            (false, "edit-undo-symbolic", "Annuler"),
            (true, "edit-redo-symbolic", "Rétablir"),
        ] {
            let h = self.clone();
            let b = icon(name, tip);
            let update = refresh.clone();
            b.connect_clicked(move |_| {
                if h.restore(redo) {
                    h.studio
                        .status
                        .set_text(if redo { "Action rétablie" } else { "Action annulée" });
                    update()
                }
            });
            bar.append(&b);
        }
    }
    pub fn transform(self: &Rc<Self>, bar: &gtk::Box, refresh: Rc<dyn Fn()>) {
        for (mode, ico, tip) in [
            (0, "object-flip-horizontal-symbolic", "Miroir horizontal"),
            (1, "object-flip-vertical-symbolic", "Miroir vertical"),
            (2, "object-rotate-right-symbolic", "Rotation à droite"),
            (
                3,
                "zoom-fit-best-symbolic",
                "Centrer les pixels opaques sans redimensionner",
            ),
        ] {
            let b = icon(ico, tip);
            let h = self.clone();
            let update = refresh.clone();
            b.connect_clicked(move |_| {
                let Some(img) = crate::sprites::image(&h.value()) else {
                    return;
                };
                h.checkpoint();
                h.replace(crate::sprites::value(&crate::sprites::transform(&img, mode)));
                update();
            });
            bar.append(&b)
        }
        for import in [true, false] {
            let b = icon(
                if import {
                    "document-open-symbolic"
                } else {
                    "document-save-as-symbolic"
                },
                if import {
                    "Importer un PNG (côtés multiples de 8, 256 au plus)"
                } else {
                    "Exporter en PNG"
                },
            );
            let h = self.clone();
            let update = refresh.clone();
            b.connect_clicked(move |button| {
                let parent = button.root().and_downcast::<gtk::Window>();
                let dialog = gtk::FileChooserNative::new(
                    Some(if import {
                        "Importer un sprite"
                    } else {
                        "Exporter le sprite"
                    }),
                    parent.as_ref(),
                    if import {
                        gtk::FileChooserAction::Open
                    } else {
                        gtk::FileChooserAction::Save
                    },
                    None,
                    None,
                );
                if !import {
                    dialog.set_current_name(&format!("{}.png", h.name))
                }
                let hist = h.clone();
                let update = update.clone();
                dialog.connect_response(move |d, r| {
                    if r == gtk::ResponseType::Accept {
                        if let Some(path) = d.file().and_then(|f| f.path()) {
                            let result = if import {
                                load(&path).map(|img| {
                                    hist.checkpoint();
                                    hist.replace(crate::sprites::value(&img));
                                    update();
                                })
                            } else {
                                match crate::sprites::image(&hist.value()) {
                                    Some(img) => save_png(&img, &path).map_err(|e| e.to_string()),
                                    None => Err("Sprite invalide".into()),
                                }
                            };
                            hist.studio.status.set_text(&match result {
                                Ok(()) => format!("Image · {}", path.display()),
                                Err(e) => e,
                            });
                        }
                    }
                    d.destroy();
                });
                dialog.show();
            });
            bar.append(&b);
        }
    }
}
fn load(path: &std::path::Path) -> Result<crate::sprites::Image, String> {
    let sheet = crate::sheet::read(path)?;
    let (w, h) = (sheet.w, sheet.h);
    let side = |n: usize| (crate::sprites::MIN..=crate::sprites::MAX).contains(&n) && n % 8 == 0;
    if !side(w) || !side(h) {
        return Err(format!(
            "PNG aux côtés multiples de 8, de 8 à 256 pixels, requis ({w} × {h}) · pour une planche, utiliser « Importer une planche PNG » du panneau Projet"
        ));
    }
    let px = sheet.px.iter().map(|&p| crate::sheet::nearest(p)).collect();
    Ok(crate::sprites::Image { w, h, px })
}
fn save_png(img: &crate::sprites::Image, path: &std::path::Path) -> Result<(), png::EncodingError> {
    let mut raw = Vec::with_capacity(img.px.len() * 4);
    for &i in &img.px {
        raw.extend(&COLORS[i as usize].to_be_bytes()[1..]);
        raw.push(if i == 0 { 0 } else { 255 })
    }
    let mut output = vec![];
    let mut enc = png::Encoder::new(&mut output, img.w as u32, img.h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(&raw)?;
    writer.finish()?;
    fs::write(path, output)?;
    Ok(())
}
pub fn fill(v: &mut Value, at: usize, ink: usize) {
    if let Some(mut img) = crate::sprites::image(v) {
        crate::sprites::fill(&mut img, at, ink as u8);
        *v = crate::sprites::value(&img);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graphic() {
        let mut v = crate::sprites::value(&crate::sprites::Image::blank(16, 16));
        for i in 0..16 {
            v["pixels"][i * 16 + 8] = Value::from(3)
        }
        fill(&mut v, 0, 2);
        assert_eq!(v["pixels"][240], 2);
        assert_eq!(v["pixels"][255], 0);
        let path = std::env::temp_dir().join(format!("atelier-{}.png", std::process::id()));
        let img = crate::sprites::image(&v).unwrap();
        save_png(&img, &path).unwrap();
        assert_eq!(load(&path).unwrap(), img);
        let mut wide = crate::sprites::Image::blank(48, 24);
        wide.px[47] = 7;
        save_png(&wide, &path).unwrap();
        assert_eq!(load(&path).unwrap(), wide);
        let _ = fs::remove_file(path);
    }
}
