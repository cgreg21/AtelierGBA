//! Gestionnaire de projets à l’ouverture de l’atelier, comme celui de Godot :
//! projets récents, ouverture d’un dossier, création d’un projet à l’emplacement
//! choisi, et export d’un `projet.json` en dossier source.
use super::*;
use std::path::{Path, PathBuf};

fn config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("atelier-gba/projets-recents.json")
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
/// Dossiers sources connus, du plus récemment ouvert au plus ancien.
pub fn recents() -> Vec<(PathBuf, u64)> {
    let v: Value = fs::read(config())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(Value::Null);
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((PathBuf::from(e["chemin"].as_str()?), e["ouvert"].as_u64().unwrap_or(0))))
        .collect()
}
fn store(list: &[(PathBuf, u64)]) {
    let v: Vec<Value> = list
        .iter()
        .map(|(p, t)| serde_json::json!({"chemin": p.display().to_string(), "ouvert": t}))
        .collect();
    let path = config();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(path, serde_json::to_vec_pretty(&v).unwrap_or_default());
}
/// Place le dossier en tête des projets récents.
pub fn remember(dir: &Path) {
    let mut list = recents();
    list.retain(|(p, _)| p != dir);
    list.insert(0, (dir.to_owned(), now()));
    list.truncate(40);
    store(&list);
}
fn forget(dir: &Path) {
    let mut list = recents();
    list.retain(|(p, _)| p != dir);
    store(&list);
}
/// Ouvre un projet dans son propre processus : chemin de dossier ou nom de la bibliothèque.
fn launch(arg: &str) -> std::io::Result<()> {
    let mut child = std::process::Command::new(std::env::current_exe()?)
        .args(["--project", arg])
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}
fn ago(t: u64) -> String {
    let d = now().saturating_sub(t);
    match d {
        0..=3599 => "il y a moins d’une heure".into(),
        3600..=86399 => format!("il y a {} h", d / 3600),
        _ => format!("il y a {} j", d / 86400),
    }
}
fn default_location() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Projets GBA")
}

#[derive(Clone)]
enum Item {
    /// Dossier source et date de dernière ouverture.
    Source(PathBuf, u64),
}
impl Item {
    fn title(&self) -> String {
        match self {
            Item::Source(p, _) => p
                .file_name()
                .map_or(p.display().to_string(), |n| n.to_string_lossy().to_string()),
        }
    }
}

struct Manager {
    app: gtk::Application,
    window: gtk::ApplicationWindow,
    list: gtk::ListBox,
    items: RefCell<Vec<Item>>,
    search: gtk::SearchEntry,
    sort: gtk::DropDown,
    status: gtk::Label,
    remove: gtk::Button,
}

pub fn run() {
    let app = gtk::Application::builder()
        .application_id("fr.ateliergba.Projets")
        .build();
    app.connect_activate(|a| {
        if let Some(w) = a.active_window() {
            w.present()
        } else {
            window(a)
        }
    });
    app.run_with_args(&["atelier-gba"]);
}

fn window(app: &gtk::Application) {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("theme.css"));
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().unwrap(),
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Atelier GBA · Projets")
        .default_width(920)
        .default_height(580)
        .build();
    let head = gtk::HeaderBar::new();
    let brand = row(8);
    let logo = label("AG", "logo");
    brand.append(&logo);
    brand.append(&label("Gestionnaire de projets", "strong"));
    head.set_title_widget(Some(&brand));
    window.set_titlebar(Some(&head));

    let body = row(12);
    body.set_margin_top(12);
    body.set_margin_bottom(12);
    body.set_margin_start(12);
    body.set_margin_end(12);
    let left = col(8);
    left.set_hexpand(true);
    let tools = row(6);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Rechercher · nom ou chemin")
        .hexpand(true)
        .build();
    tools.append(&search);
    let sort = gtk::DropDown::from_strings(&["Récents d’abord", "Nom A → Z", "Nom Z → A"]);
    sort.set_tooltip_text(Some("Trier la liste"));
    tools.append(&sort);
    left.append(&tools);
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::Single);
    left.append(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    );
    let status = label("", "muted");
    status.set_wrap(true);
    left.append(&status);
    body.append(&left);

    let side = col(6);
    side.set_size_request(210, -1);
    let open = gtk::Button::with_label("Ouvrir");
    open.add_css_class("suggested-action");
    let create = gtk::Button::with_label("Nouveau projet…");
    let import = gtk::Button::with_label("Importer un dossier…");
    import.set_tooltip_text(Some("Ajouter à la liste un dossier qui contient projet.atelier"));
    let remove = gtk::Button::with_label("Retirer de la liste");
    remove.set_tooltip_text(Some("Retirer de la liste sans rien supprimer sur le disque"));
    for b in [&open, &create, &import] {
        side.append(b);
    }
    side.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    side.append(&remove);
    side.append(&grow());
    let hint = label(
        "Un projet est un dossier de sources : projet.atelier, scènes, scripts .gbs, sprites .bmp, musiques et sons. Les compilations restent hors du projet.",
        "muted",
    );
    hint.set_wrap(true);
    hint.set_max_width_chars(26);
    side.append(&hint);
    body.append(&side);
    window.set_child(Some(&body));

    let m = Rc::new(Manager {
        app: app.clone(),
        window: window.clone(),
        list,
        items: RefCell::new(vec![]),
        search,
        sort,
        status,
        remove,
    });
    m.fill();
    let a = m.clone();
    m.search.connect_search_changed(move |_| a.fill());
    let a = m.clone();
    m.sort.connect_selected_notify(move |_| a.fill());
    let a = m.clone();
    m.list.connect_row_selected(move |_, _| a.sync());
    let a = m.clone();
    m.list.connect_row_activated(move |_, _| a.open_selected());
    let a = m.clone();
    open.connect_clicked(move |_| a.open_selected());
    let a = m.clone();
    create.connect_clicked(move |_| a.create_dialog());
    let a = m.clone();
    import.connect_clicked(move |_| a.import());
    let a = m.clone();
    m.remove.connect_clicked(move |_| {
        if let Some(Item::Source(p, _)) = a.selected() {
            forget(&p);
            a.status
                .set_text(&format!("{} retiré de la liste · rien n’a été supprimé", p.display()));
            a.fill();
        }
    });
    window.present();
}

impl Manager {
    fn selected(&self) -> Option<Item> {
        let row = self.list.selected_row()?;
        let i: usize = row.widget_name().parse().ok()?;
        self.items.borrow().get(i).cloned()
    }
    fn sync(&self) {
        let item = self.selected();
        self.remove.set_sensitive(matches!(item, Some(Item::Source(..))));
    }
}

mod projects;
