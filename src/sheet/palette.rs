use super::*;
pub fn loss(sheet: &Rgba, grid: &Grid, cells: &[&Cell]) -> Loss {
    let mut l = Loss::default();
    let mut colors = BTreeSet::new();
    let mut exact = BTreeSet::new();
    let mut worst = 0;
    for c in cells {
        let (ox, oy) = grid.origin(c.col, c.row);
        for y in 0..grid.h {
            for x in 0..grid.w {
                let p = sheet.at(ox + x, oy + y);
                if (1..255).contains(&p[3]) {
                    l.translucent += 1;
                }
                if p[3] < 128 {
                    continue;
                }
                l.opaque += 1;
                let src = [p[0], p[1], p[2]];
                let d = distance(rgb(nearest(p) as usize), src);
                colors.insert(src);
                if d == 0 {
                    exact.insert(src);
                } else {
                    l.changed += 1;
                    worst = worst.max(d);
                }
            }
        }
    }
    l.colors = colors.len();
    l.exact = exact.len();
    l.worst = (worst as f64).sqrt().round() as u32;
    l
}
/// Noms libres `base_1`, `base_2`… pour `n` images.
pub fn names(p: &Value, base: &str, n: usize) -> Result<Vec<String>, String> {
    let taken = |name: &str| {
        !p["scene"][name].is_null() || crate::project::GROUPS.iter().any(|(g, _, _)| !p[*g][name].is_null())
    };
    let suffix = n.to_string().len() + 1;
    if !crate::project::valid(base) || base.len() + suffix > 24 {
        return Err(format!(
            "Nom de base invalide · minuscules, chiffres et _, {} caractères au plus",
            24 - suffix
        ));
    }
    let list: Vec<String> = (1..=n).map(|i| format!("{base}_{i}")).collect();
    if let Some(t) = list.iter().find(|n| taken(n)) {
        return Err(format!("{t} existe déjà · choisir un autre nom de base"));
    }
    Ok(list)
}
