use super::*;

impl Theme {
    /// Schéma GtkSourceView : fond, marge, ligne courante, sélection,
    /// parenthèses, espaces dessinés et mini-carte aux couleurs du thème.
    pub fn scheme_xml(&self) -> String {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let (bg, fg) = (hex(&self.base()), hex(&self.text()));
        let line = hex(&self.current_line());
        let sel = hex(&self.selected());
        let margin = hex(&self.margin());
        let bracket = hex(&theme::mix(self.selected(), self.text(), 0.15));
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<style-scheme id="{id}" name="{name}" version="1.0">
  <description>Atelier GBA</description>
  <style name="text" foreground="{fg}" background="{bg}"/>
  <style name="selection" background="{sel}"/>
  <style name="selection-unfocused" background="{sel}"/>
  <style name="cursor" foreground="{fg}"/>
  <style name="current-line" background="{line}"/>
  <style name="line-numbers" foreground="{margin}" background="{bg}"/>
  <style name="current-line-number" foreground="{fg}" background="{line}" bold="true"/>
  <style name="bracket-match" background="{bracket}" bold="true"/>
  <style name="bracket-mismatch" underline="error"/>
  <style name="search-match" background="{sel}"/>
  <style name="draw-spaces" foreground="{line}"/>
  <style name="map-overlay" background="{sel}"/>
  <style name="right-margin" foreground="{margin}"/>
</style-scheme>
"#,
            id = esc(&self.scheme_id()),
            name = esc(&self.name),
        )
    }
}
/// Thèmes fournis puis thèmes personnels valides (un fichier `.json` par
/// thème, ou un tableau de thèmes). Un thème personnel du même nom remplace
/// celui fourni.
pub fn themes() -> Vec<Theme> {
    let mut all: Vec<Theme> = serde_json::from_str(BUILTIN).expect("thèmes fournis");
    let mut files: Vec<_> = fs::read_dir(themes_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    for path in files {
        let Ok(bytes) = fs::read(&path) else { continue };
        let found: Vec<Theme> = serde_json::from_slice::<Vec<Theme>>(&bytes)
            .or_else(|_| serde_json::from_slice::<Theme>(&bytes).map(|t| vec![t]))
            .unwrap_or_default();
        for t in found.into_iter().filter(Theme::valid) {
            all.retain(|o| o.name != t.name);
            all.push(t);
        }
    }
    all
}
pub fn themes_dir() -> std::path::PathBuf {
    glib::user_config_dir().join("atelier-gba/themes")
}
/// Écrit les schémas GtkSourceView des thèmes et les rend visibles.
pub(super) fn install_schemes(themes: &[Theme]) {
    let dir = glib::user_cache_dir().join("atelier-gba/styles");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    for t in themes {
        let _ = fs::write(dir.join(format!("{}.xml", t.scheme_id())), t.scheme_xml());
    }
    let manager = sourceview5::StyleSchemeManager::default();
    let path = dir.to_string_lossy().to_string();
    if !manager.search_path().iter().any(|p| p.as_str() == path) {
        manager.append_search_path(&path);
    }
    manager.force_rescan();
}

impl Default for Options {
    fn default() -> Self {
        Self {
            palette: "Système".into(),
            size: 0,
        }
    }
}

impl Options {
    pub(super) fn path() -> std::path::PathBuf {
        glib::user_config_dir().join("atelier-gba/editeur.json")
    }
    pub(super) fn load() -> Self {
        let mut o: Self = fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if !(10..=30).contains(&o.size) {
            o.size = 0;
        }
        o
    }
    pub(super) fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        fs::create_dir_all(path.parent().unwrap())?;
        gtk::gio::File::for_path(path)
            .replace_contents(
                &serde_json::to_vec_pretty(self)?,
                None,
                false,
                gtk::gio::FileCreateFlags::PRIVATE,
                gtk::gio::Cancellable::NONE,
            )
            .map_err(std::io::Error::other)?;
        Ok(())
    }
}

impl Style {
    pub fn new() -> Rc<Self> {
        let provider = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(
            &gdk::Display::default().unwrap(),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 2,
        );
        let style = Rc::new(Self {
            options: RefCell::new(Options::load()),
            themes: RefCell::new(vec![]),
            provider,
        });
        style.reload();
        style
    }
    /// Relit les thèmes personnels et régénère les schémas.
    pub fn reload(&self) {
        let all = themes();
        install_schemes(&all);
        {
            let mut o = self.options.borrow_mut();
            if o.palette != "Système" && !all.iter().any(|t| t.name == o.palette) {
                o.palette = "Système".into();
            }
        }
        *self.themes.borrow_mut() = all;
        self.css();
    }
    pub fn names(&self) -> Vec<String> {
        std::iter::once("Système".to_owned())
            .chain(self.themes.borrow().iter().map(|t| t.name.clone()))
            .collect()
    }
    pub(super) fn current(&self) -> Option<Theme> {
        let name = self.options.borrow().palette.clone();
        self.themes.borrow().iter().find(|t| t.name == name).cloned()
    }
    pub(super) fn css(&self) {
        let o = self.options.borrow();
        let mut css = String::new();
        if o.size != 0 {
            css += &format!("textview.gbs, textview.gbs text {{font-size:{}px;}}", o.size);
        }
        drop(o);
        if let Some(t) = self.current() {
            css += &format!(
                "textview.gbs, textview.gbs text {{background:{bg}; color:{fg}; caret-color:{fg};}} \
                 textview.gbs text selection {{background:{sel}; color:{fg};}}",
                bg = hex(&t.base()),
                fg = hex(&t.text()),
                sel = hex(&t.selected()),
            );
        }
        self.provider.load_from_data(&css);
    }
    /// Ctrl + molette ou Ctrl + ± : taille du texte des scripts, de 10 à 30 px,
    /// enregistrée comme dans les préférences. `0` revient à la taille du système.
    pub fn zoom(&self, step: i8) -> u8 {
        let mut o = self.options.borrow_mut();
        o.size = match step {
            0 => 0,
            _ => {
                let from = if o.size == 0 { 14 } else { o.size as i16 };
                (from + step as i16).clamp(10, 30) as u8
            }
        };
        let _ = o.save();
        let size = o.size;
        drop(o);
        self.css();
        size
    }
    pub fn attach(self: &Rc<Self>, view: &gtk::TextView) {
        view.add_css_class("gbs");
        let table = view.buffer().tag_table();
        for name in TAGS {
            if table.lookup(name).is_none() {
                view.buffer().create_tag(Some(name), &[]);
            }
        }
        let style = self.clone();
        view.connect_map(move |v| style.apply(v));
        self.apply(view);
    }
}
