use super::*;

/// Planche de 6 images 16 × 16 sur 2 lignes, espacées de 2 pixels, avec
/// une marge de 1 : chaque case porte la couleur de palette i + 1, sauf
/// la dernière qui reste vide.
fn sheet() -> Rgba {
    let grid = Grid {
        w: 16,
        h: 16,
        x: 1,
        y: 1,
        gap_x: 2,
        gap_y: 2,
    };
    let (w, h) = (1 + 3 * 16 + 2 * 2 + 3, 1 + 2 * 16 + 2 + 1);
    let mut s = Rgba {
        w,
        h,
        px: vec![[0, 0, 0, 0]; w * h],
    };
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
fn import_rename_reopen() {
    let original: Value = serde_json::from_str(include_str!("../../templates/relais.json")).unwrap();
    let mut p = original.clone();
    let img = Rgba {
        w: 96,
        h: 16,
        px: vec![[255, 255, 255, 255]; 96 * 16],
    };
    let sheet = decode(&encode(&img)).unwrap();
    let cells = cut(&sheet, &Grid::guess(&sheet)).unwrap();
    let names = import(&mut p, "course_test", &cells.iter().collect::<Vec<_>>(), "Pas").unwrap();
    assert_eq!(names.len(), 6);
    for scene in ["crete", "vallee"] {
        p["scene"][scene]["Hero"]["animation"]["clips"]["marche"]["frames"] =
            Value::Array(names.iter().map(|n| serde_json::json!([n, 6])).collect());
    }
    let plan = crate::usages::rename(&p, "sprite", &names[0], "foulee").unwrap();
    let reopened = crate::recovery::parse(&serde_json::to_vec(&plan.project).unwrap()).unwrap();
    assert_eq!(crate::usages::of(&reopened, "sprite", "foulee").len(), 2);
    crate::project::code(&reopened).unwrap();
    assert!(original["sprite"]["foulee"].is_null());
}
#[test]
fn grid_cutting() {
    let s = sheet();
    assert_eq!(decode(&encode(&s)).unwrap(), s);
    let grid = Grid {
        w: 16,
        h: 16,
        x: 1,
        y: 1,
        gap_x: 2,
        gap_y: 2,
    };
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
    let wide = Rgba {
        w: 96,
        h: 16,
        px: vec![[0; 4]; 96 * 16],
    };
    assert_eq!(
        Grid::guess(&wide),
        Grid {
            w: 16,
            h: 16,
            x: 0,
            y: 0,
            gap_x: 0,
            gap_y: 0
        }
    );
    let odd = Rgba {
        w: 40,
        h: 24,
        px: vec![[0; 4]; 40 * 24],
    };
    assert_eq!((Grid::guess(&odd).w, Grid::guess(&odd).h), (8, 8));
}

#[test]
fn colour_losses() {
    let mut s = sheet();
    let grid = Grid {
        w: 16,
        h: 16,
        x: 1,
        y: 1,
        gap_x: 2,
        gap_y: 2,
    };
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
    let mut p: Value = serde_json::from_str(include_str!("../../templates/sommet.json")).unwrap();
    let s = sheet();
    let grid = Grid {
        w: 16,
        h: 16,
        x: 1,
        y: 1,
        gap_x: 2,
        gap_y: 2,
    };
    let cells = cut(&s, &grid).unwrap();
    let kept: Vec<&Cell> = cells.iter().filter(|c| !c.empty).collect();
    let list = import(&mut p, "marche", &kept, "Planches/marche").unwrap();
    assert_eq!(list, ["marche_1", "marche_2", "marche_3", "marche_4", "marche_5"]);
    assert_eq!(crate::usages::folder(&p, "sprite", "marche_3"), "Planches/marche");
    assert!(crate::sprites::image(&p["sprite"]["marche_2"])
        .unwrap()
        .px
        .iter()
        .all(|&x| x == 2));
    crate::project::validate(&p).unwrap();
    assert!(import(&mut p, "marche", &kept, "").unwrap_err().contains("existe déjà"));
    assert!(names(&p, "Marche", 2).is_err());
    assert!(names(&p, "un_nom_beaucoup_trop_long", 2).is_err());
    assert_eq!(base_name("Héros-Marche (v2)"), "heros_marche_v2");
    assert_eq!(base_name("01 sheet"), "planche_01_sheet");
    assert!(crate::project::valid(&base_name("§§§")));
}
