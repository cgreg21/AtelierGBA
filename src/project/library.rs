pub(crate) use crate::services::templates::*;
use crate::*;
use std::io;
use std::path::{Path, PathBuf};
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_owned()
}
fn projects() -> PathBuf {
    root().join("projets")
}
pub fn folder(name: &str) -> io::Result<PathBuf> {
    crate::services::projects::folder_in(&projects(), name)
}
fn create(name: &str, p: &Value) -> io::Result<()> {
    crate::services::projects::create_in(&projects(), name, p).map(|_| ())
}
fn open(name: &str) -> io::Result<()> {
    let p = disk::load(&folder(name)?)?;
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
    let manager = gtk::Button::with_label("Gestionnaire de projets…");
    manager.set_tooltip_text(Some("Ouvrir, créer ou importer un dossier de projet, comme dans Godot"));
    manager.connect_clicked(|_| {
        if let Ok(exe) = std::env::current_exe() {
            if let Ok(mut child) = std::process::Command::new(exe).env_remove("ATELIER_TEST").spawn() {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
        }
    });
    panel.append(&manager);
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
    let actions = gtk::Grid::builder().row_spacing(4).column_spacing(4).build();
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
        let mut names = vec![];
        if let Ok(files) = fs::read_dir(root().join("projets")) {
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().to_string();
                if valid(&name) && disk::is_source(&file.path()) {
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
    const DUPLICATE: &str = "Dupliquer";
    const RECOVER: &str = "Récupérer";
    for (i, title) in TEMPLATES.into_iter().chain([DUPLICATE, RECOVER]).enumerate() {
        let b = gtk::Button::with_label(if title == "Vide" { "Nouveau" } else { title });
        let st = st.clone();
        let field = field.clone();
        let e = error.clone();
        b.connect_clicked(move |_| {
            let name = field.text().trim().to_owned();
            let created = match title {
                RECOVER => recover(&name),
                DUPLICATE => create(&name, &st.data.borrow()),
                _ => template_named(title).and_then(|p| create(&name, &p)),
            };
            e.set_text(&match created.and_then(|_| open(&name)) {
                Ok(()) if title == RECOVER => "Version précédente ouverte dans une copie".into(),
                Ok(()) => "Projet ouvert dans une autre fenêtre".into(),
                Err(error) => error.to_string(),
            });
        });
        if title == RECOVER {
            b.set_tooltip_text(Some("Copier la version précédente du projet actif sous un nouveau nom"));
        }
        actions.attach(&b, i as i32 % 3, i as i32 / 3, 1, 1);
    }
    btn
}
#[test]
fn template() {
    assert!(code(&template_named("Vide").unwrap()).unwrap().contains("n_Hero.control"));
    assert!(folder("../test").is_err())
}
pub fn restore_snapshot(name: &str) -> io::Result<()> {
    crate::services::projects::rescue_in(&projects(), name, Path::new(".")).map(|_| ())
}
pub fn rescue() -> io::Result<()> {
    let name = crate::services::projects::rescue_name(&projects());
    restore_snapshot(&name)?;
    open(&name)
}
pub fn recover(name: &str) -> io::Result<()> {
    crate::services::projects::recover_in(&projects(), name, Path::new(".")).map(|_| ())
}
pub fn new_project(name: &str, template: Option<&str>) -> io::Result<()> {
    let title = match template {
        None => "Vide",
        Some("rpg") => "RPG",
        Some("action") => "Action-aventure",
        Some("balises") => "Trois Balises",
        Some("relais") => "Relais",
        Some(other) => return Err(io::Error::other(format!("Modèle inconnu · {other}"))),
    };
    create(name, &template_named(title)?)
}

#[test]
fn platform_signals() {
    let mut p = template_named("Plateforme").unwrap();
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
    let p = template_named("Relais").unwrap();
    assert_eq!(p["start"], "crete");
    assert_eq!(p["scene"]["crete"]["Garde"]["instance"], "ennemi");
    assert_eq!(p["scene"]["vallee"]["Garde"]["instance"], "ennemi");
    let cpp = code(&p).unwrap();
    assert!(cpp.contains("int current=resume_game("));
    assert!(cpp.contains("int scene_vallee()"));
}
