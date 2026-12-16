use super::*;
pub(super) fn load(path: &Path, panels: &mut Vec<Built>) -> Result<(), String> {
    // SAFETY: le dossier des plugins appartient à l’utilisateur, qui y place
    // lui-même les plugins auxquels il fait confiance.
    let desc = unsafe { open_library(path) }?;
    // SAFETY: chaînes valides tant que la bibliothèque est chargée, c’est-à-dire toujours.
    let name = unsafe { desc.name.as_str() }.to_owned();
    if name.is_empty() {
        return Err("plugin sans nom".into());
    }
    if LOADED.with(|l| l.borrow().iter().any(|p| p.name == name)) {
        return Err(format!("un plugin nommé {name} est déjà chargé"));
    }
    let ctx = Box::leak(Box::new(name.clone())) as *const String as *mut c_void;
    let api: &'static HostApi = Box::leak(Box::new(HostApi {
        abi: abi::ABI_VERSION,
        ctx,
        project: host_project,
        apply: host_apply,
        report: host_report,
        open: host_open,
    }));
    let descs = if desc.panels.is_null() || desc.panel_count == 0 {
        &[][..]
    } else {
        // SAFETY: tableau décrit par le plugin, valide tant qu’il est chargé.
        unsafe { std::slice::from_raw_parts(desc.panels, desc.panel_count) }
    };
    let mut count = 0;
    for panel in descs {
        // SAFETY: chaînes valides tant que la bibliothèque est chargée.
        let (title, icon) = unsafe { (panel.title.as_str(), panel.icon.as_str()) };
        let ptr = (panel.build)(api);
        if ptr.is_null() {
            return Err(format!("le panneau {title} n’a pas pu être construit"));
        }
        // SAFETY: le plugin transfère une référence pleine vers un GtkWidget.
        let widget = unsafe { gtk::Widget::from_glib_full(ptr as *mut gtk::ffi::GtkWidget) };
        panels.push((name.clone(), title.to_owned(), icon.to_owned(), widget));
        count += 1;
    }
    LOADED.with(|l| {
        l.borrow_mut().push(Loaded {
            name,
            // SAFETY: chaînes valides tant que la bibliothèque est chargée.
            version: unsafe { desc.version.as_str() }.to_owned(),
            description: unsafe { desc.description.as_str() }.to_owned(),
            path: path.to_owned(),
            panels: count,
            event: desc.event,
        })
    });
    Ok(())
}
/// Charge les plugins et ajoute le bouton Extensions au rail.
pub fn install(st: &Rc<Studio>, rail: &gtk::Box, window: &gtk::ApplicationWindow) {
    if !enabled() {
        return;
    }
    STUDIO.with(|s| *s.borrow_mut() = Rc::downgrade(st));
    let dir = folder();
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| {
            d.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "so"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut panels = vec![];
    let mut errors = vec![];
    for path in &files {
        if inactive(path) {
            continue;
        }
        if let Err(e) = load(path, &mut panels) {
            errors.push(format!("{} · {e}", path.display()));
        }
    }
    if !errors.is_empty() {
        st.message(&format!("Plugins non chargés\n{}", errors.join("\n")));
    }
    let book = gtk::Notebook::builder().scrollable(true).build();
    for (_, title, icon, widget) in panels {
        let tab = row(6);
        tab.append(&gtk::Image::from_icon_name(&icon));
        tab.append(&gtk::Label::new(Some(&title)));
        book.append_page(&widget, Some(&tab));
    }
    book.append_page(&summary(&dir, &errors), Some(&gtk::Label::new(Some("Plugins"))));
    let extensions = gtk::Window::builder()
        .title("Extensions")
        .transient_for(window)
        .default_width(460)
        .default_height(560)
        .hide_on_close(true)
        .child(&book)
        .build();
    let count = LOADED.with(|l| l.borrow().len());
    let button = icon(
        "application-x-addon-symbolic",
        &format!("Extensions · {count} plugin{}", if count > 1 { "s" } else { "" }),
    );
    button.connect_clicked(move |_| extensions.present());
    rail.append(&button);
}
pub(super) fn inactive(path: &Path) -> bool {
    path.with_extension("so.disabled").try_exists().unwrap_or(true)
}
pub(super) fn set_active(path: &Path, active: bool) -> io::Result<()> {
    if path.extension().is_none_or(|ext| ext != "so") || !path.is_file() {
        return Err(io::Error::other("Bibliothèque .so absente"));
    }
    let flag = path.with_extension("so.disabled");
    if active {
        if inactive(path) {
            if fs::read(&flag)? != b"atelier-gba disabled" {
                return Err(io::Error::other("Fichier de désactivation inconnu"));
            }
            fs::remove_file(flag)?;
        }
    } else if !inactive(path) {
        use std::io::Write;
        fs::File::create_new(flag)?.write_all(b"atelier-gba disabled")?;
    }
    Ok(())
}
pub fn activate_file(name: &str, active: bool) -> io::Result<()> {
    if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
        return Err(io::Error::other("Nom de bibliothèque attendu"));
    }
    set_active(&folder().join(name), active)
}
#[test]
fn plugin_switch() {
    let dir = std::env::temp_dir().join(format!("atelier-switch-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("atelier.so");
    fs::write(&path, b"stub").unwrap();
    set_active(&path, false).unwrap();
    assert!(inactive(&path));
    set_active(&path, true).unwrap();
    assert!(!inactive(&path));
    assert_eq!(fs::read(&path).unwrap(), b"stub");
    assert!(activate_file("../atelier.so", true).is_err());
    fs::remove_dir_all(dir).unwrap();
}
