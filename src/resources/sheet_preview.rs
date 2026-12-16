use super::*;
pub(super) fn install(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<Cutting>>,
    img: Rc<sheet::Rgba>,
) -> Rc<impl Fn(i32, i32) -> (f64, f64, f64)> {
    let picture = surface(&img);
    // Échelle et décalage de l’aperçu, partagés entre dessin et clic.
    let fit = {
        let img = img.clone();
        move |w: i32, h: i32| {
            let s = (w as f64 / img.w as f64).min(h as f64 / img.h as f64).min(8.);
            let s = if s >= 1. { s.floor() } else { s };
            (
                s,
                (w as f64 - img.w as f64 * s) / 2.,
                (h as f64 - img.h as f64 * s) / 2.,
            )
        }
    };
    let fit = Rc::new(fit);
    {
        let (state, fit, img) = (state.clone(), fit.clone(), img.clone());
        area.set_draw_func(move |area, c, w, h| {
            let palette = theme::Palette::from(area);
            let (s, ox, oy) = fit(w, h);
            c.save().ok();
            c.translate(ox, oy);
            c.scale(s, s);
            // Damier sous la transparence.
            for y in (0..img.h).step_by(8) {
                for x in (0..img.w).step_by(8) {
                    editor::color(c, if (x / 8 + y / 8) % 2 == 0 { 0x2a2d3a } else { 0x343849 });
                    c.rectangle(x as f64, y as f64, 8., 8.);
                    let _ = c.fill();
                }
            }
            if let Some(p) = &picture {
                let _ = c.set_source_surface(p, 0., 0.);
                c.source().set_filter(gtk::cairo::Filter::Nearest);
                let _ = c.paint();
            }
            c.restore().ok();
            let st = state.borrow();
            let g = st.grid;
            let mut index = 0;
            c.set_font_size(11.);
            for cell in &st.cells {
                let (x, y) = g.origin(cell.col, cell.row);
                let (x, y) = (ox + x as f64 * s, oy + y as f64 * s);
                let (w, h) = (g.w as f64 * s, g.h as f64 * s);
                if cell.empty {
                    c.set_source_rgba(0., 0., 0., 0.45);
                    c.rectangle(x, y, w, h);
                    let _ = c.fill();
                    continue;
                }
                if st.excluded.contains(&(cell.col, cell.row)) {
                    c.set_source_rgba(0.9, 0.2, 0.3, 0.35);
                    c.rectangle(x, y, w, h);
                    let _ = c.fill();
                    c.set_source_rgba(0.95, 0.3, 0.4, 0.9);
                    c.move_to(x, y);
                    c.line_to(x + w, y + h);
                    c.move_to(x + w, y);
                    c.line_to(x, y + h);
                    let _ = c.stroke();
                    continue;
                }
                index += 1;
                editor::color(c, theme::rgb(palette.accent));
                c.set_line_width(1.5);
                c.rectangle(x + 0.75, y + 0.75, w - 1.5, h - 1.5);
                let _ = c.stroke();
                if w >= 18. {
                    c.move_to(x + 3., y + 12.);
                    let _ = c.show_text(&index.to_string());
                }
            }
        });
    }
    fit
}
