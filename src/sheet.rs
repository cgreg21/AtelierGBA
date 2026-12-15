//! Import d’une planche PNG : lecture, grille de découpage, rapprochement
//! des couleurs vers la palette de 15 couleurs et rapport des pertes.
use crate::project::COLORS;
use crate::sprites::{Image, MAX, MIN};
use serde_json::Value;
use std::collections::BTreeSet;

/// Plus grande planche acceptée, en pixels de côté.
pub const LIMIT: usize = 4096;

/// Image PNG décodée en RVBA 8 bits.
#[derive(Clone, Debug, PartialEq)]
pub struct Rgba {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

impl Rgba {
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        self.px[y * self.w + x]
    }
}

pub fn decode(bytes: &[u8]) -> Result<Rgba, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| format!("PNG illisible · {e}"))?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    if w == 0 || h == 0 || w > LIMIT || h > LIMIT {
        return Err(format!("PNG de 1 à {LIMIT} pixels de côté requis ({w} × {h})"));
    }
    if reader.info().animation_control.is_some() {
        return Err("PNG animé non pris en charge".into());
    }
    let mut data = vec![0u8; w * h * 4];
    let frame = reader.next_frame(&mut data).map_err(|e| e.to_string())?;
    let samples = frame.color_type.samples();
    let px = data[..frame.buffer_size()]
        .chunks_exact(samples)
        .map(|p| match *p {
            [r, g, b, a] => Ok([r, g, b, a]),
            [r, g, b] => Ok([r, g, b, 255]),
            [l, a] => Ok([l, l, l, a]),
            [l] => Ok([l, l, l, 255]),
            _ => Err("PNG non reconnu".to_owned()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Rgba { w, h, px })
}

pub fn read(path: &std::path::Path) -> Result<Rgba, String> {
    decode(&std::fs::read(path).map_err(|e| e.to_string())?)
}

fn rgb(index: usize) -> [u8; 3] {
    let b = COLORS[index].to_be_bytes();
    [b[1], b[2], b[3]]
}

fn distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|k| (a[k] as i32 - b[k] as i32).pow(2) as u32).sum()
}

/// Index de palette le plus proche ; 0 pour un pixel transparent.
pub fn nearest(p: [u8; 4]) -> u8 {
    if p[3] < 128 {
        return 0;
    }
    let c = [p[0], p[1], p[2]];
    (1..16).min_by_key(|&j| distance(rgb(j), c)).unwrap() as u8
}

/// Grille de découpage, en pixels de la planche.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub x: usize,
    pub y: usize,
    pub gap_x: usize,
    pub gap_y: usize,
}

impl Grid {
    /// Cases de 16 × 16, ou de la plus grande taille qui divise la planche.
    pub fn guess(sheet: &Rgba) -> Self {
        let pick = |n: usize| {
            [16, 32, 8, 64, 24, 48]
                .into_iter()
                .find(|c| n % c == 0 && n >= *c)
                .unwrap_or(16)
        };
        Self { w: pick(sheet.w), h: pick(sheet.h), x: 0, y: 0, gap_x: 0, gap_y: 0 }
    }
    pub fn valid(&self) -> Result<(), String> {
        let side = |n: usize| (MIN..=MAX).contains(&n) && n % 8 == 0;
        if !side(self.w) || !side(self.h) {
            return Err(format!(
                "Case de {} × {} : côtés multiples de 8, de 8 à 256",
                self.w, self.h
            ));
        }
        Ok(())
    }
    /// Colonnes et lignes entières dans la planche.
    pub fn count(&self, sheet: &Rgba) -> (usize, usize) {
        let fit = |size: usize, start: usize, cell: usize, gap: usize| {
            if start + cell > size { 0 } else { (size - start - cell) / (cell + gap) + 1 }
        };
        (
            fit(sheet.w, self.x, self.w, self.gap_x),
            fit(sheet.h, self.y, self.h, self.gap_y),
        )
    }
    /// Coin haut gauche de la case (col, row).
    pub fn origin(&self, col: usize, row: usize) -> (usize, usize) {
        (self.x + col * (self.w + self.gap_x), self.y + row * (self.h + self.gap_y))
    }
}

/// Une case de la planche, avant import.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub col: usize,
    pub row: usize,
    pub image: Image,
    pub empty: bool,
}

/// Cases dans l’ordre de lecture, gauche à droite puis haut en bas.
pub fn cut(sheet: &Rgba, grid: &Grid) -> Result<Vec<Cell>, String> {
    grid.valid()?;
    let (cols, rows) = grid.count(sheet);
    if cols * rows == 0 {
        return Err("Aucune case entière dans la planche · réduire la case ou la marge".into());
    }
    let mut out = vec![];
    for row in 0..rows {
        for col in 0..cols {
            let (ox, oy) = grid.origin(col, row);
            let mut image = Image::blank(grid.w, grid.h);
            for y in 0..grid.h {
                for x in 0..grid.w {
                    image.px[y * grid.w + x] = nearest(sheet.at(ox + x, oy + y));
                }
            }
            let empty = image.px.iter().all(|&p| p == 0);
            out.push(Cell { col, row, image, empty });
        }
    }
    Ok(out)
}

/// Ce que la conversion à la palette fait perdre, sur les cases retenues.
#[derive(Debug, Default, PartialEq)]
pub struct Loss {
    /// Pixels opaques.
    pub opaque: usize,
    /// Pixels opaques dont la couleur n’est pas dans la palette.
    pub changed: usize,
    /// Couleurs distinctes de la source, et celles qui sont exactes.
    pub colors: usize,
    pub exact: usize,
    /// Pixels semi-transparents, rendus opaques ou transparents.
    pub translucent: usize,
    /// Plus grand écart RVB, de 0 à 441.
    pub worst: u32,
}

impl Loss {
    pub fn text(&self) -> String {
        if self.opaque == 0 {
            return "Aucun pixel opaque".into();
        }
        let mut parts = vec![format!(
            "{} couleur(s) d’origine, {} exacte(s) dans la palette",
            self.colors, self.exact
        )];
        if self.changed > 0 {
            parts.push(format!(
                "{} % des pixels changent de couleur, écart maximal {}",
                (self.changed * 100).div_ceil(self.opaque),
                self.worst
            ));
        } else {
            parts.push("aucune perte de couleur".into());
        }
        if self.translucent > 0 {
            parts.push(format!(
                "{} pixel(s) semi-transparent(s) arrondis",
                self.translucent
            ));
        }
        parts.join(" · ")
    }
    /// Pertes visibles : couleur nettement différente ou transparence partielle.
    pub fn noticeable(&self) -> bool {
        self.worst > 48 || self.translucent > 0
    }
}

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
        !p["scene"][name].is_null()
            || crate::project::GROUPS.iter().any(|(g, _, _)| !p[*g][name].is_null())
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

/// Ajoute les cases au projet, rangées dans `folder` si non vide.
pub fn import(p: &mut Value, base: &str, cells: &[&Cell], folder: &str) -> Result<Vec<String>, String> {
    if cells.is_empty() {
        return Err("Aucune case retenue".into());
    }
    let list = names(p, base, cells.len())?;
    for (name, c) in list.iter().zip(cells) {
        p["sprite"][name] = crate::sprites::value(&c.image);
        if !folder.is_empty() {
            crate::usages::set_folder(p, "sprite", name, folder)?;
        }
    }
    Ok(list)
}

/// Nom de base tiré du nom de fichier : minuscules, chiffres et _.
pub fn base_name(stem: &str) -> String {
    let mut s: String = stem
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' => c,
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => '_',
        })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_');
    let s = if s.starts_with(|c: char| c.is_ascii_lowercase()) { s.to_owned() } else { format!("planche_{s}") };
    s.trim_end_matches('_').chars().take(18).collect::<String>().trim_end_matches('_').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Planche de 6 images 16 × 16 sur 2 lignes, espacées de 2 pixels, avec
    /// une marge de 1 : chaque case porte la couleur de palette i + 1, sauf
    /// la dernière qui reste vide.
    fn sheet() -> Rgba {
        let grid = Grid { w: 16, h: 16, x: 1, y: 1, gap_x: 2, gap_y: 2 };
        let (w, h) = (1 + 3 * 16 + 2 * 2 + 3, 1 + 2 * 16 + 2 + 1);
        let mut s = Rgba { w, h, px: vec![[0, 0, 0, 0]; w * h] };
        for i in 0..5 {
            let (ox, oy) = grid.origin(i % 3, i / 3);
            let c = rgb(i + 1);
            for y in 0..16 {
                for x in 0..16 {
                    s.px[(oy + y) * w + ox + x] = [c[0], c[1], c[2], 255];
                }
            }
        }
        s
    }

    fn encode(s: &Rgba) -> Vec<u8> {
        let mut out = vec![];
        let mut enc = png::Encoder::new(&mut out, s.w as u32, s.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&s.px.concat()).unwrap();
        w.finish().unwrap();
        out
    }

    #[test]
    fn migrate_import_rename_reopen(){
        let original: Value=serde_json::from_str(include_str!("../templates/relais.json")).unwrap();
        let (mut p,report)=crate::format::migrate(&original).unwrap();
        assert!(report.unresolved.is_empty());
        let img=Rgba{w:96,h:16,px:vec![[255,255,255,255];96*16]};
        let sheet=decode(&encode(&img)).unwrap();
        let cells=cut(&sheet,&Grid::guess(&sheet)).unwrap();
        let names=import(&mut p,"course_test",&cells.iter().collect::<Vec<_>>(),"Pas").unwrap();
        assert_eq!(names.len(),6);
        for scene in ["crete","vallee"]{
            p["scene"][scene]["Hero"]["animation"]["clips"]["marche"]["frames"]=Value::Array(names.iter().map(|n|serde_json::json!([n,6])).collect());
        }
        let plan=crate::usages::rename(&p,"sprite",&names[0],"foulee").unwrap();
        let reopened=crate::recovery::parse(&serde_json::to_vec(&plan.project).unwrap()).unwrap();
        assert_eq!(crate::usages::of(&reopened,"sprite","foulee").len(),2);
        crate::project::code(&reopened).unwrap();
        assert!(original["sprite"]["foulee"].is_null());
    }
    #[test]
    fn grid_cutting() {
        let s = sheet();
        assert_eq!(decode(&encode(&s)).unwrap(), s);
        let grid = Grid { w: 16, h: 16, x: 1, y: 1, gap_x: 2, gap_y: 2 };
        assert_eq!(grid.count(&s), (3, 2));
        let cells = cut(&s, &grid).unwrap();
        assert_eq!(cells.len(), 6);
        assert_eq!(cells.iter().filter(|c| c.empty).count(), 1);
        assert!(cells[5].empty);
        assert!(cells[4].image.px.iter().all(|&p| p == 5));
        // Sans la marge, la grille est décalée et mélange les cases.
        let shifted = cut(&s, &Grid { x: 0, y: 0, ..grid }).unwrap();
        assert!(!shifted[0].image.px.iter().all(|&p| p == 1));
        assert!(cut(&s, &Grid { w: 12, ..grid }).unwrap_err().contains("multiples de 8"));
        assert!(cut(&s, &Grid { w: 64, ..grid }).unwrap_err().contains("Aucune case"));
        let wide = Rgba { w: 96, h: 16, px: vec![[0; 4]; 96 * 16] };
        assert_eq!(Grid::guess(&wide), Grid { w: 16, h: 16, x: 0, y: 0, gap_x: 0, gap_y: 0 });
        let odd = Rgba { w: 40, h: 24, px: vec![[0; 4]; 40 * 24] };
        assert_eq!((Grid::guess(&odd).w, Grid::guess(&odd).h), (8, 8));
    }

    #[test]
    fn colour_losses() {
        let mut s = sheet();
        let grid = Grid { w: 16, h: 16, x: 1, y: 1, gap_x: 2, gap_y: 2 };
        let cells = cut(&s, &grid).unwrap();
        let kept: Vec<&Cell> = cells.iter().filter(|c| !c.empty).collect();
        let exact = loss(&s, &grid, &kept);
        assert_eq!((exact.colors, exact.exact, exact.changed), (5, 5, 0));
        assert!(exact.text().contains("aucune perte"));
        assert!(!exact.noticeable());
        // Un pixel hors palette et un pixel à moitié transparent.
        let (ox, oy) = grid.origin(0, 0);
        s.px[oy * s.w + ox] = [10, 200, 30, 255];
        s.px[oy * s.w + ox + 1] = [10, 200, 30, 100];
        let l = loss(&s, &grid, &kept);
        assert_eq!((l.colors, l.changed, l.translucent), (6, 1, 1));
        assert!(l.worst > 0);
        assert!(l.text().contains("semi-transparent"));
        assert!(l.noticeable());
        assert_eq!(nearest([1, 2, 3, 0]), 0);
    }

    #[test]
    fn importing_into_a_project() {
        let mut p: Value = serde_json::from_str(include_str!("../templates/sommet.json")).unwrap();
        let s = sheet();
        let grid = Grid { w: 16, h: 16, x: 1, y: 1, gap_x: 2, gap_y: 2 };
        let cells = cut(&s, &grid).unwrap();
        let kept: Vec<&Cell> = cells.iter().filter(|c| !c.empty).collect();
        let list = import(&mut p, "marche", &kept, "Planches/marche").unwrap();
        assert_eq!(list, ["marche_1", "marche_2", "marche_3", "marche_4", "marche_5"]);
        assert_eq!(crate::usages::folder(&p, "sprite", "marche_3"), "Planches/marche");
        assert!(crate::sprites::image(&p["sprite"]["marche_2"]).unwrap().px.iter().all(|&x| x == 2));
        crate::project::validate(&p).unwrap();
        assert!(import(&mut p, "marche", &kept, "").unwrap_err().contains("existe déjà"));
        assert!(names(&p, "Marche", 2).is_err());
        assert!(names(&p, "un_nom_beaucoup_trop_long", 2).is_err());
        assert_eq!(base_name("Héros-Marche (v2)"), "heros_marche_v2");
        assert_eq!(base_name("01 sheet"), "planche_01_sheet");
        assert!(crate::project::valid(&base_name("§§§")));
    }
}
