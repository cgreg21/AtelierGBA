use super::*;
pub(super) fn palette(selected: Rc<Cell<usize>>) -> gtk::Grid {
    let palette = gtk::Grid::builder().row_spacing(3).column_spacing(3).build();
    let mut first = None;
    for (i, c) in COLORS.iter().enumerate() {
        let b = gtk::ToggleButton::new();
        b.add_css_class("swatch");
        let chip = gtk::Label::new(None);
        chip.set_markup(&if i == 0 {
            "×".into()
        } else {
            format!("<span foreground='#{c:06x}' size='large'>■</span>")
        });
        b.set_child(Some(&chip));
        b.set_tooltip_text(Some(&format!("{i}   #{c:06X}")));
        if let Some(ref other) = first {
            b.set_group(Some(other))
        } else {
            first = Some(b.clone())
        }
        let sel = selected.clone();
        b.connect_toggled(move |b| {
            if b.is_active() {
                sel.set(i)
            }
        });
        b.set_active(i == 5);
        palette.attach(&b, i as i32 % 8, i as i32 / 8, 1, 1);
    }
    palette
}
