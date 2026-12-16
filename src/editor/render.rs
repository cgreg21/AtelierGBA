use super::*;
pub(super) fn install_grid_renderer(
    s: &Rc<Studio>,
    k: &'static str,
    name: &str,
    area: &gtk::DrawingArea,
    volume: gtk::ToggleButton,
    track_id: Rc<Cell<usize>>,
    position: Rc<Cell<usize>>,
    highlight: audio_edit::Selection,
) {
    let sprite = k == "sprite";
    let music = k == "musique";
    let cols = if k == "son" { 8 } else { 16 };
    let rows = if sprite { 16 } else { 8 };
    let st = s.clone();
    let n = name.to_owned();
    area.set_draw_func(move |area, c, w, h| {
        let palette = theme::Palette::from(area);
        let data = &st.data.borrow()[k][&n];
        if data.is_null() {
            return;
        }
        if k == "son" && data.is_object() {
            let samples = tracker::sample(data);
            let audio = &samples[44..];
            let selected = audio_edit::range(&highlight, audio.len());
            if selected.len() != audio.len() {
                c.set_source_rgba(0.25, 0.6, 1., 0.22);
                let scale = w as f64 / audio.len() as f64;
                c.rectangle(
                    selected.start as f64 * scale,
                    0.,
                    selected.len() as f64 * scale,
                    h as f64,
                );
                let _ = c.fill();
            }
            color(c, palette.shade(0.3));
            c.set_line_width(1.);
            c.move_to(0., h as f64 / 2.);
            c.line_to(w as f64, h as f64 / 2.);
            let _ = c.stroke();
            color(c, theme::rgb(palette.accent));
            for x in 0..w as usize {
                let a = x * audio.len() / w as usize;
                let b = ((x + 1) * audio.len() / w as usize).max(a + 1);
                let slice = &audio[a..b];
                c.move_to(x as f64, (255. - *slice.iter().max().unwrap() as f64) * h as f64 / 256.);
                c.line_to(
                    x as f64,
                    1. + (255. - *slice.iter().min().unwrap() as f64) * h as f64 / 256.,
                );
            }
            let _ = c.stroke();
            return;
        }
        let image = if sprite { crate::sprites::image(data) } else { None };
        if sprite && image.is_none() {
            return;
        }
        let notes = match &image {
            Some(img) => img.px.clone(),
            None if music => tracker::track(data, track_id.get()),
            None => bytes(data),
        };
        let (cols, rows) = image.as_ref().map_or((cols, rows), |img| (img.w as i32, img.h as i32));
        let v = &notes[if sprite { 0 } else { position.get() * 16 }..];
        let levels = volume.is_active();
        let (d, x, y) = geometry(w, h, cols, rows);
        for j in 0..rows {
            if !sprite {
                color(c, palette.shade(0.85));
                c.move_to(x - 22., y + (j as f64 + 0.6) * d);
                let _ = c.show_text(if levels {
                    ["8", "7", "6", "5", "4", "3", "2", "1"][j as usize]
                } else {
                    ["C5", "B4", "A4", "G4", "F4", "E4", "D4", "C4"][j as usize]
                });
            }
            for i in 0..cols {
                let base = if (i + j) % 2 == 0 {
                    palette.shade(0.07)
                } else {
                    palette.shade(0.13)
                };
                let rgb = if sprite {
                    let val = v[(j * cols + i) as usize];
                    if val == 0 {
                        base
                    } else {
                        COLORS[val as usize]
                    }
                } else if levels {
                    if v.get(8 + i as usize).copied().unwrap_or(8) >= 8 - j as u8 {
                        theme::rgb(palette.success)
                    } else {
                        palette.shade(0.07)
                    }
                } else if v[i as usize] == 8 - j as u8 {
                    if music {
                        theme::rgb(palette.accent)
                    } else {
                        theme::rgb(palette.warning)
                    }
                } else if i % 4 == 0 {
                    palette.shade(0.19)
                } else {
                    palette.shade(0.07)
                };
                color(c, rgb);
                let gap = if d >= 4. { 1. } else { 0. };
                c.rectangle(x + i as f64 * d, y + j as f64 * d, d - gap, d - gap);
                let _ = c.fill();
            }
        }
        // Coupes entre sprites matériels quand l’image en compte plusieurs.
        if let Some(img) = &image {
            let l = crate::sprites::layout(img.w, img.h);
            if l.count() > 1 {
                c.set_source_rgba(1., 0.35, 0.55, 0.8);
                c.set_line_width(1.5);
                for i in 1..l.cols {
                    let px = x + (i * l.pw) as f64 * d - 0.5;
                    c.move_to(px, y);
                    c.line_to(px, y + rows as f64 * d);
                }
                for j in 1..l.rows {
                    let py = y + (j * l.ph) as f64 * d - 0.5;
                    c.move_to(x, py);
                    c.line_to(x + cols as f64 * d, py);
                }
                let _ = c.stroke();
            }
        }
    });
}
