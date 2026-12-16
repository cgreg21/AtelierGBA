use super::*;
/// Choisir une planche PNG puis ouvrir la fenêtre de découpage.
pub fn import_sheet(st: &Rc<Studio>, from: &impl IsA<gtk::Widget>) {
    let parent = from.root().and_downcast::<gtk::Window>();
    let dialog = gtk::FileChooserNative::new(
        Some("Importer une planche PNG"),
        parent.as_ref(),
        gtk::FileChooserAction::Open,
        None,
        None,
    );
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Images PNG"));
    filter.add_mime_type("image/png");
    filter.add_pattern("*.png");
    filter.add_pattern("*.PNG");
    dialog.add_filter(&filter);
    let st = st.clone();
    dialog.connect_response(move |d, r| {
        if r == gtk::ResponseType::Accept {
            if let Some(path) = d.file().and_then(|f| f.path()) {
                match sheet::read(&path) {
                    Ok(img) => {
                        let stem = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        sheet_window(&st, parent.as_ref(), img, &sheet::base_name(&stem));
                    }
                    Err(e) => st.status.set_text(&e),
                }
            }
        }
        d.destroy();
    });
    dialog.show();
}

impl Cutting {
    pub(super) fn kept(&self) -> Vec<&sheet::Cell> {
        self.cells
            .iter()
            .filter(|c| !c.empty && !self.excluded.contains(&(c.col, c.row)))
            .collect()
    }
}
/// Planche en surface Cairo, alpha prémultiplié.
pub(super) fn surface(img: &sheet::Rgba) -> Option<gtk::cairo::ImageSurface> {
    let mut s = gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32, img.w as i32, img.h as i32).ok()?;
    let stride = s.stride() as usize;
    {
        let mut data = s.data().ok()?;
        for y in 0..img.h {
            for x in 0..img.w {
                let [r, g, b, a] = img.at(x, y);
                let m = |c: u8| (c as u32 * a as u32 / 255) as u32;
                let argb = (a as u32) << 24 | m(r) << 16 | m(g) << 8 | m(b);
                data[y * stride + x * 4..y * stride + x * 4 + 4].copy_from_slice(&argb.to_ne_bytes());
            }
        }
    }
    s.mark_dirty();
    Some(s)
}
pub(crate) fn sheet_scenario(st: &Rc<Studio>) {
    let img = sheet::Rgba {
        w: 64,
        h: 64,
        px: vec![[255, 0, 0, 255]; 4096],
    };
    sheet_window(st, None, img, "rivage");
}
