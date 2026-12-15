use super::*;
use std::io;
use std::path::{Path, PathBuf};
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
pub fn folder(name: &str) -> io::Result<PathBuf> {
    if name == "Orbite" {
        return Ok(root());
    }
    if !valid(name) {
        return Err(io::Error::other("Nom de projet invalide"));
    }
    Ok(root().join("projets").join(name))
}
fn starter() -> Value {
    let mut p: Value = serde_json::from_str(include_str!("../tests/orbite.json")).unwrap();
    p["script"]["depart"]=Value::from("extends Node2D\n\nfunc _ready():\n    pass\n\nfunc _process(delta):\n    if Input.is_action_just_pressed(\"a\"):\n        $Son.play()\n");
    let mut world = scene::empty();
    world["World"]["script"] = Value::from("depart");
    world["Hero"] = scene::node("Player2D", "World");
    world["Hero"]["asset"] = Value::from("fusee");
    world["Son"] = scene::node("AudioPlayer", "Hero");
    world["Son"]["asset"] = Value::from("laser");
    p["scene"] = serde_json::json!({"niveau":world});
    p["start"] = Value::from("niveau");
    p
}
fn create(name: &str, p: &Value) -> io::Result<()> {
    // Un projet neuf est toujours au format courant.
    let (p, _) = crate::format::migrate(p).map_err(io::Error::other)?;
    let p = &p;
    let path = folder(name)?;
    fs::create_dir_all(root().join("projets"))?;
    fs::create_dir(&path)?;
    fs::write(path.join("projet.json"), serde_json::to_string_pretty(p)?)?;
    Ok(())
}
fn open(name: &str) -> io::Result<()> {
    let p: Value = serde_json::from_slice(&fs::read(folder(name)?.join("projet.json"))?)?;
    validate(&p)
        .and_then(|_| scene::validate(&p))
        .map_err(io::Error::other)?;
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .args(["--project", name])
        .env_remove("ATELIER_TEST")
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
pub fn menu(st: &Rc<Studio>, name: &str) -> gtk::MenuButton {
    let btn = gtk::MenuButton::builder()
        .label(name)
        .tooltip_text("Ouvrir, créer ou dupliquer un projet")
        .build();
    let popup = gtk::Popover::new();
    btn.set_popover(Some(&popup));
    let panel = col(7);
    popup.set_child(Some(&panel));
    panel.append(&label("Mes projets", "strong"));
    let list = col(3);
    panel.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .min_content_width(260)
            .min_content_height(110)
            .build(),
    );
    let field = gtk::Entry::builder()
        .placeholder_text("Nom du projet · ex. mon_jeu")
        .build();
    panel.append(&field);
    let actions = gtk::Grid::builder()
        .row_spacing(4)
        .column_spacing(4)
        .build();
    panel.append(&actions);
    let error = label("", "muted");
    error.set_wrap(true);
    error.set_max_width_chars(32);
    panel.append(&error);
    let current = name.to_owned();
    let err = error.clone();
    popup.connect_show(move |_| {
        while let Some(w) = list.first_child() {
            list.remove(&w)
        }
        let mut names = vec!["Orbite".to_owned()];
        if let Ok(files) = fs::read_dir(root().join("projets")) {
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().to_string();
                if valid(&name) && file.path().join("projet.json").is_file() {
                    names.push(name)
                }
            }
        }
        names.sort();
        for n in names {
            let b = gtk::Button::with_label(&n);
            if n == current {
                b.add_css_class("selected")
            }
            let e = err.clone();
            b.connect_clicked(move |_| {
                if let Err(msg) = open(&n) {
                    e.set_text(&msg.to_string())
                }
            });
            list.append(&b);
        }
    });
    for (i, (title, mode)) in [
        ("Nouveau", 0),
        ("Plateforme", 1),
        ("Ascension", 3),
        ("Luciole", 4),
        ("Patrouille", 5),
        ("Aventure", 6),
        ("Relais", 7),
        ("Trois Balises", 9),
        ("RPG", 10),
        ("Action-aventure", 11),
        ("Dupliquer", 2),
        ("Récupérer", 8),
    ]
    .into_iter()
    .enumerate()
    {
        let b = gtk::Button::with_label(title);
        let st = st.clone();
        let field = field.clone();
        let e = error.clone();
        b.connect_clicked(move |_| {
            let name = field.text().trim().to_owned();
            if mode == 8 {
                match recover(&name).and_then(|_| open(&name)) {
                    Ok(()) => e.set_text("Version précédente ouverte dans une copie"),
                    Err(error) => e.set_text(&error.to_string()),
                }
                return;
            }
            let p = if mode == 10 {
                rpg()
            } else if mode == 11 {
                action()
            } else if mode == 9 {
                beacons()
            } else if mode == 7 {
                relay()
            } else if mode == 6 {
                serde_json::from_str(include_str!("../templates/aventure.json")).unwrap()
            } else if mode == 5 {
                serde_json::from_str(include_str!("../templates/patrouille.json")).unwrap()
            } else if mode == 4 {
                serde_json::from_str(include_str!("../templates/luciole.json")).unwrap()
            } else if mode == 3 {
                serde_json::from_str(include_str!("../templates/ascension.json")).unwrap()
            } else if mode == 1 {
                platform()
            } else if mode == 2 {
                st.data.borrow().clone()
            } else {
                starter()
            };
            if let Err(msg) = create(&name, &p).and_then(|_| open(&name)) {
                e.set_text(&msg.to_string())
            } else {
                e.set_text("Projet ouvert dans une autre fenêtre")
            }
        });
        if mode == 8 {
            b.set_tooltip_text(Some(
                "Copier la version précédente du projet actif sous un nouveau nom",
            ));
        }
        actions.attach(&b, i as i32 % 3, i as i32 / 3, 1, 1);
    }
    btn
}
#[test]
fn template() {
    assert!(code(&starter()).unwrap().contains("n_Hero.control"));
    assert!(folder("../test").is_err())
}
fn rpg() -> Value {
    serde_json::from_str(include_str!("../templates/rpg.json")).unwrap()
}
fn action() -> Value {
    serde_json::from_str(include_str!("../templates/action.json")).unwrap()
}
#[test]
fn genres() {
    for p in [rpg(), action()] {
        code(&p).unwrap();
    }
}
fn beacons() -> Value {
    serde_json::from_str(include_str!("../templates/balises.json")).unwrap()
}
fn relay() -> Value {
    serde_json::from_str(include_str!("../templates/relais.json")).unwrap()
}
pub fn restore_snapshot(name: &str) -> io::Result<()> {
    create(name, &recovery::latest(Path::new("."))?)
}
pub fn rescue() -> io::Result<()> {
    let name = (1..)
        .map(|i| format!("secours{i}"))
        .find(|n| !root().join("projets").join(n).exists())
        .unwrap();
    restore_snapshot(&name)?;
    open(&name)
}
pub fn recover(name: &str) -> io::Result<()> {
    let p = recovery::previous(Path::new("."))
        .map_err(|e| io::Error::other(format!("Version précédente indisponible · {e}")))?;
    create(name, &p)
}
/// Copie migrée d’un projet d’ancien format, avec `migration.txt`.
/// Renvoie le nom de la copie et le rapport.
pub fn migrate_copy(name: &str, p: &Value) -> io::Result<(String, String)> {
    let (q, report) = crate::format::migrate(p).map_err(io::Error::other)?;
    let copy = crate::format::copy_name(name, |n| folder(n).map_or(true, |f| f.exists()));
    create(&copy, &q)?;
    let text = report.text(name, &copy);
    fs::write(folder(&copy)?.join("migration.txt"), &text)?;
    Ok((copy, text))
}

/// Fenêtre affichée à l’ouverture d’un projet d’ancien format : rapport
/// prévisionnel, puis création de la copie migrée et ouverture de celle-ci.
pub fn migration_window(app: &gtk::Application, p: &Value, name: &str) {
    let win = gtk::ApplicationWindow::builder()
        .application(app)
        .title(format!("Atelier GBA — migration de {name}"))
        .default_width(620)
        .default_height(460)
        .build();
    let panel = col(12);
    panel.set_margin_top(18);
    panel.set_margin_bottom(18);
    panel.set_margin_start(18);
    panel.set_margin_end(18);
    let from = crate::format::version(p).unwrap_or(1);
    panel.append(&label(
        &format!(
            "Projet au format {from} · cette version de l’EDI utilise le format {}",
            crate::format::VERSION
        ),
        "strong",
    ));
    let copy = crate::format::copy_name(name, |n| folder(n).map_or(true, |f| f.exists()));
    let intro = label(
        &format!(
            "Pour protéger l’original, l’EDI crée une copie migrée nommée « {copy} » et l’ouvre.              Le projet {name} reste intact et lisible par l’ancienne version."
        ),
        "body",
    );
    intro.set_wrap(true);
    panel.append(&intro);
    let preview = match crate::format::migrate(p) {
        Ok((_, report)) => report.text(name, &copy),
        Err(e) => format!("Migration impossible · {e}"),
    };
    let text = gtk::TextView::builder()
        .editable(false)
        .monospace(true)
        .wrap_mode(gtk::WrapMode::WordChar)
        .left_margin(10)
        .top_margin(10)
        .build();
    text.buffer().set_text(&preview);
    panel.append(
        &gtk::ScrolledWindow::builder()
            .child(&text)
            .vexpand(true)
            .build(),
    );
    let note = label("", "muted");
    note.set_wrap(true);
    panel.append(&note);
    let actions = row(8);
    let close = gtk::Button::with_label("Fermer sans migrer");
    let go = gtk::Button::with_label("Créer la copie migrée et l’ouvrir");
    go.add_css_class("suggested-action");
    actions.append(&close);
    actions.append(&grow());
    actions.append(&go);
    panel.append(&actions);
    win.set_child(Some(&panel));
    let w = win.downgrade();
    close.connect_clicked(move |_| {
        if let Some(w) = w.upgrade() {
            w.close()
        }
    });
    let (w, p, name) = (win.downgrade(), p.clone(), name.to_owned());
    go.connect_clicked(
        move |b| match migrate_copy(&name, &p).and_then(|(copy, _)| open(&copy)) {
            Ok(()) => {
                if let Some(w) = w.upgrade() {
                    w.close()
                }
            }
            Err(e) => {
                b.set_sensitive(false);
                note.set_text(&format!("Migration impossible · {e}"));
            }
        },
    );
    win.present();
}

pub fn new_project(name: &str, template: Option<&str>) -> io::Result<()> {
    match template {
        None => create(name, &starter()),
        Some("rpg") => create(name, &rpg()),
        Some("action") => create(name, &action()),
        Some("balises") => create(name, &beacons()),
        Some("relais") => create(name, &relay()),
        _ => Err(io::Error::other("Modèle inconnu")),
    }
}

fn platform() -> Value {
    serde_json::from_str(include_str!("../templates/sommet.json")).unwrap()
}
#[test]
fn platform_signals() {
    let mut p = platform();
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("n_Hero.control(2,352,true,5"));
    assert!(cpp.contains("n_Camera.wx()") && cpp.contains("n_Guide.finished"));
    assert_eq!(layers::tile_xy(149), (14, 9));
    assert_eq!(layers::tile_xy(150), (15, 0));
    assert_eq!(layers::tile_xy(299), (29, 9));
    p["scene"]["crete"]["Timer"] = scene::node("Timer", "World");
    p["script"]["course"] =
        Value::from("func _on_Timer_timeout():\n    if $Hero.is_on_floor():\n        $Bip.play()");
    assert!(code(&p).unwrap().contains("if(n_Timer.timeout)"));
    p["script"]["course"] = Value::from("func _on_Timer_finished():\n    pass");
    assert!(code(&p).unwrap_err().contains("ligne 1"));
    p["script"]["course"] = Value::from("");
    p["scene"]["crete"]["Guide"]["text"] = Value::from("une||trois");
    assert!(code(&p).unwrap_err().contains("pages ASCII"));
}

#[test]
fn relay_template() {
    let p = relay();
    assert_eq!(p["start"], "crete");
    assert_eq!(p["scene"]["crete"]["Garde"]["instance"], "ennemi");
    assert_eq!(p["scene"]["vallee"]["Garde"]["instance"], "ennemi");
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("int current=resume_game("));
    assert!(cpp.contains("int scene_vallee()"));
}
