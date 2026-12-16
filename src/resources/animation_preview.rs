use super::*;
pub(super) fn install(
    animation_settings: &gtk::Box,
    state: Rc<RefCell<Cutting>>,
    fps: gtk::SpinButton,
    repeat: gtk::CheckButton,
    backwards: gtk::CheckButton,
) {
    let preview = gtk::DrawingArea::builder().content_width(80).content_height(80).build();
    preview.set_tooltip_text(Some("Aperçu en palette GBA · cliquer pour rejouer"));
    animation_settings.append(&preview);
    let start = Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    {
        let (state, fps, repeat, start) = (state.clone(), fps.clone(), repeat.clone(), start.clone());
        preview.set_draw_func(move |_, c, w, h| {
            let state = state.borrow();
            let kept = state.kept();
            if kept.is_empty() {
                return;
            }
            let rate = fps.value_as_int();
            let duration = (60 + rate / 2) / rate;
            let tick = (start.get().elapsed().as_secs_f64() * 60. / duration as f64) as usize;
            let i = if repeat.is_active() {
                tick % kept.len()
            } else {
                tick.min(kept.len() - 1)
            };
            let i = if backwards.is_active() { kept.len() - 1 - i } else { i };
            let img = &kept[i].image;
            let scale = (w as f64 / img.w as f64).min(h as f64 / img.h as f64);
            c.translate(
                (w as f64 - img.w as f64 * scale) / 2.,
                (h as f64 - img.h as f64 * scale) / 2.,
            );
            c.scale(scale, scale);
            for (i, &pixel) in img.px.iter().enumerate() {
                if pixel != 0 {
                    editor::color(c, crate::project::COLORS[pixel as usize]);
                    c.rectangle((i % img.w) as f64, (i / img.w) as f64, 1., 1.);
                    let _ = c.fill();
                }
            }
        });
    }
    let restart = gtk::GestureClick::new();
    restart.connect_pressed(move |_, _, _, _| start.set(std::time::Instant::now()));
    preview.add_controller(restart);
    preview.add_tick_callback(|area, _| {
        area.queue_draw();
        glib::ControlFlow::Continue
    });
}
