//! Coloration des scripts GBS : thèmes, schémas GtkSourceView générés
//! pour la marge, la ligne courante et la sélection, et analyse lexicale.
use super::*;
use gtk::gdk::RGBA;
use serde::{Deserialize, Serialize};

/// Catégories colorées, dans l’ordre des étiquettes du tampon.
pub const TAGS: [&str; 14] = [
    "keyword", "control", "declaration", "constant", "builtin", "type", "function",
    "definition", "member", "node", "number", "string", "comment", "operator",
];

/// Un thème de coloration. Seuls le nom, le fond et le texte sont
/// obligatoires ; une couleur absente reprend celle d’une catégorie voisine.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub background: String,
    pub foreground: String,
    pub line: Option<String>,
    pub selection: Option<String>,
    pub gutter: Option<String>,
    pub keyword: Option<String>,
    pub control: Option<String>,
    pub declaration: Option<String>,
    pub constant: Option<String>,
    pub builtin: Option<String>,
    #[serde(rename = "type")]
    pub types: Option<String>,
    pub function: Option<String>,
    pub definition: Option<String>,
    pub member: Option<String>,
    pub node: Option<String>,
    pub number: Option<String>,
    pub string: Option<String>,
    pub comment: Option<String>,
    pub operator: Option<String>,
    pub italic_comments: bool,
    pub bold_keywords: bool,
}

/// Thèmes fournis. Même format que les thèmes personnels.
const BUILTIN: &str = r##"[
{"name":"Monokai","background":"#272822","foreground":"#f8f8f2","line":"#3e3d32","selection":"#49483e","gutter":"#90908a",
 "keyword":"#f92672","control":"#f92672","declaration":"#66d9ef","constant":"#ae81ff","builtin":"#66d9ef","type":"#66d9ef",
 "function":"#a6e22e","definition":"#a6e22e","node":"#fd971f","number":"#ae81ff","string":"#e6db74","comment":"#75715e","operator":"#f92672","italic_comments":true},
{"name":"Dracula","background":"#282a36","foreground":"#f8f8f2","line":"#44475a","selection":"#44475a","gutter":"#6272a4",
 "keyword":"#ff79c6","control":"#ff79c6","declaration":"#8be9fd","constant":"#bd93f9","builtin":"#8be9fd","type":"#8be9fd",
 "function":"#50fa7b","definition":"#50fa7b","node":"#ffb86c","number":"#bd93f9","string":"#f1fa8c","comment":"#6272a4","operator":"#ff79c6"},
{"name":"Darcula","background":"#2b2b2b","foreground":"#a9b7c6","line":"#323232","selection":"#214283","gutter":"#606366",
 "keyword":"#cc7832","control":"#cc7832","declaration":"#cc7832","constant":"#cc7832","builtin":"#8888c6","type":"#b5b6e3",
 "function":"#ffc66d","definition":"#ffc66d","member":"#9876aa","node":"#9876aa","number":"#6897bb","string":"#6a8759","comment":"#808080","italic_comments":true,"bold_keywords":true},
{"name":"One Dark","background":"#282c34","foreground":"#abb2bf","line":"#2c313c","selection":"#3e4451","gutter":"#636d83",
 "keyword":"#c678dd","control":"#c678dd","declaration":"#c678dd","constant":"#d19a66","builtin":"#e5c07b","type":"#e5c07b",
 "function":"#61afef","definition":"#61afef","member":"#e06c75","node":"#e06c75","number":"#d19a66","string":"#98c379","comment":"#7f848e","operator":"#56b6c2","italic_comments":true},
{"name":"Tokyo Night","background":"#1a1b26","foreground":"#c0caf5","line":"#292e42","selection":"#283457","gutter":"#3b4261",
 "keyword":"#bb9af7","control":"#bb9af7","declaration":"#9d7cd8","constant":"#ff9e64","builtin":"#2ac3de","type":"#2ac3de",
 "function":"#7aa2f7","definition":"#7aa2f7","member":"#73daca","node":"#7dcfff","number":"#ff9e64","string":"#9ece6a","comment":"#565f89","operator":"#89ddff","italic_comments":true},
{"name":"Catppuccin Mocha","background":"#1e1e2e","foreground":"#cdd6f4","line":"#2a2b3c","selection":"#45475a","gutter":"#6c7086",
 "keyword":"#cba6f7","control":"#cba6f7","declaration":"#cba6f7","constant":"#fab387","builtin":"#f38ba8","type":"#f9e2af",
 "function":"#89b4fa","definition":"#89b4fa","member":"#b4befe","node":"#94e2d5","number":"#fab387","string":"#a6e3a1","comment":"#7f849c","operator":"#89dceb","italic_comments":true},
{"name":"Nord","background":"#2e3440","foreground":"#d8dee9","line":"#3b4252","selection":"#434c5e","gutter":"#4c566a",
 "keyword":"#81a1c1","control":"#81a1c1","declaration":"#81a1c1","constant":"#81a1c1","builtin":"#8fbcbb","type":"#8fbcbb",
 "function":"#88c0d0","definition":"#88c0d0","node":"#8fbcbb","number":"#b48ead","string":"#a3be8c","comment":"#616e88","operator":"#81a1c1"},
{"name":"Gruvbox sombre","background":"#282828","foreground":"#ebdbb2","line":"#3c3836","selection":"#504945","gutter":"#7c6f64",
 "keyword":"#fb4934","control":"#fb4934","declaration":"#fb4934","constant":"#d3869b","builtin":"#fe8019","type":"#fabd2f",
 "function":"#8ec07c","definition":"#8ec07c","member":"#83a598","node":"#83a598","number":"#d3869b","string":"#b8bb26","comment":"#928374","operator":"#fe8019","italic_comments":true},
{"name":"Solarized sombre","background":"#002b36","foreground":"#839496","line":"#073642","selection":"#274642","gutter":"#586e75",
 "keyword":"#859900","control":"#859900","declaration":"#859900","constant":"#2aa198","builtin":"#cb4b16","type":"#b58900",
 "function":"#268bd2","definition":"#268bd2","node":"#6c71c4","number":"#d33682","string":"#2aa198","comment":"#586e75","operator":"#859900","italic_comments":true},
{"name":"Solarized clair","background":"#fdf6e3","foreground":"#657b83","line":"#eee8d5","selection":"#e4dcc4","gutter":"#93a1a1",
 "keyword":"#859900","control":"#859900","declaration":"#859900","constant":"#2aa198","builtin":"#cb4b16","type":"#b58900",
 "function":"#268bd2","definition":"#268bd2","node":"#6c71c4","number":"#d33682","string":"#2aa198","comment":"#93a1a1","operator":"#859900","italic_comments":true},
{"name":"GitHub clair","background":"#ffffff","foreground":"#24292f","line":"#f6f8fa","selection":"#b6e3ff","gutter":"#8c959f",
 "keyword":"#cf222e","control":"#cf222e","declaration":"#cf222e","constant":"#0550ae","builtin":"#8250df","type":"#953800",
 "function":"#8250df","definition":"#8250df","member":"#0550ae","node":"#0550ae","number":"#0550ae","string":"#0a3069","comment":"#6e7781","operator":"#cf222e"},
{"name":"Minuit","background":"#171c2b","foreground":"#dce4f6",
 "keyword":"#c6a0ff","function":"#86bcff","node":"#61e4df","number":"#ffb483","string":"#a9db88","comment":"#909db9"},
{"name":"Graphite","background":"#242629","foreground":"#e0e0e0",
 "keyword":"#ff985e","function":"#ffd580","node":"#e6a5ff","number":"#85c8ff","string":"#a3cf83","comment":"#a2a8b1"},
{"name":"Forêt","background":"#122a28","foreground":"#e0f2e7",
 "keyword":"#8fe9ae","function":"#82dbff","node":"#ffca85","number":"#ebb0ff","string":"#d2e990","comment":"#91b7aa"},
{"name":"Papier","background":"#fff9ed","foreground":"#3e3833",
 "keyword":"#93355b","function":"#20548d","node":"#007161","number":"#8a4218","string":"#48651e","comment":"#776c61"},
{"name":"Contraste élevé","background":"#000000","foreground":"#ffffff","selection":"#1f4f99",
 "keyword":"#ffff55","function":"#55ffff","node":"#ff99ff","number":"#ffb65c","string":"#99ff88","comment":"#c7c7c7","bold_keywords":true}
]"##;

fn parse(c: &str) -> Option<RGBA> {
    RGBA::parse(c).ok()
}

fn hex(c: &RGBA) -> String {
    let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c.red()), b(c.green()), b(c.blue()))
}

fn luminance(c: &RGBA) -> f32 {
    0.2126 * c.red() + 0.7152 * c.green() + 0.0722 * c.blue()
}

impl Theme {
    fn ink(&self, c: &Option<String>) -> Option<RGBA> {
        c.as_deref().and_then(parse)
    }
    pub fn base(&self) -> RGBA {
        parse(&self.background).unwrap_or(RGBA::BLACK)
    }
    pub fn text(&self) -> RGBA {
        parse(&self.foreground).unwrap_or(RGBA::WHITE)
    }
    /// Couleur d’une catégorie, ou None pour la couleur du texte.
    pub fn color(&self, tag: &str) -> Option<RGBA> {
        let or = |a: &Option<String>, b: &Option<String>| self.ink(a).or_else(|| self.ink(b));
        match tag {
            "keyword" => self.ink(&self.keyword),
            "control" => or(&self.control, &self.keyword),
            "declaration" => or(&self.declaration, &self.keyword),
            "constant" => or(&self.constant, &self.number),
            "builtin" => or(&self.builtin, &self.node),
            "type" => or(&self.types, &self.function),
            "function" => self.ink(&self.function),
            "definition" => or(&self.definition, &self.function),
            "member" => self.ink(&self.member),
            "node" => self.ink(&self.node),
            "number" => self.ink(&self.number),
            "string" => self.ink(&self.string),
            "comment" => self
                .ink(&self.comment)
                .or_else(|| Some(theme::mix(self.base(), self.text(), 0.55))),
            "operator" => self.ink(&self.operator),
            _ => None,
        }
    }
    pub fn current_line(&self) -> RGBA {
        self.ink(&self.line)
            .unwrap_or_else(|| theme::mix(self.base(), self.text(), 0.07))
    }
    pub fn selected(&self) -> RGBA {
        self.ink(&self.selection)
            .unwrap_or_else(|| theme::mix(self.base(), self.text(), 0.24))
    }
    pub fn margin(&self) -> RGBA {
        self.ink(&self.gutter)
            .or_else(|| self.color("comment"))
            .unwrap_or_else(|| theme::mix(self.base(), self.text(), 0.5))
    }
    /// Nom, fond et texte présents, et toutes les couleurs lisibles.
    pub fn valid(&self) -> bool {
        let optional = [
            &self.line, &self.selection, &self.gutter, &self.keyword, &self.control,
            &self.declaration, &self.constant, &self.builtin, &self.types, &self.function,
            &self.definition, &self.member, &self.node, &self.number, &self.string,
            &self.comment, &self.operator,
        ];
        !self.name.trim().is_empty()
            && parse(&self.background).is_some()
            && parse(&self.foreground).is_some()
            && optional.iter().all(|c| c.as_deref().is_none_or(|c| parse(c).is_some()))
    }
    /// Identifiant du schéma GtkSourceView généré.
    pub fn scheme_id(&self) -> String {
        let slug: String = self
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        format!("atelier-{slug}")
    }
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
fn install_schemes(themes: &[Theme]) {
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

#[derive(Clone, Serialize, Deserialize)]
struct Options {
    palette: String,
    size: u8,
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
    fn path() -> std::path::PathBuf {
        glib::user_config_dir().join("atelier-gba/editeur.json")
    }
    fn load() -> Self {
        let mut o: Self = fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if !(10..=30).contains(&o.size) {
            o.size = 0;
        }
        o
    }
    fn save(&self) -> std::io::Result<()> {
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
pub struct Style {
    options: RefCell<Options>,
    themes: RefCell<Vec<Theme>>,
    provider: gtk::CssProvider,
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
    fn current(&self) -> Option<Theme> {
        let name = self.options.borrow().palette.clone();
        self.themes.borrow().iter().find(|t| t.name == name).cloned()
    }
    fn css(&self) {
        let o = self.options.borrow();
        let mut css = String::new();
        if o.size != 0 {
            css += &format!(
                "textview.gbs, textview.gbs text {{font-size:{}px;}}",
                o.size
            );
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
    /// Couleurs des catégories et schéma GtkSourceView d’une vue.
    pub fn apply(&self, view: &gtk::TextView) {
        let chosen = self.current();
        let palette = theme::Palette::from(view);
        let system = |tag: &str| -> Option<RGBA> {
            let p = &palette;
            let tint = |c| theme::mix(c, p.fg, 0.38);
            Some(match tag {
                "keyword" | "control" | "declaration" => tint(p.warning),
                "function" | "definition" => tint(p.accent),
                "node" | "builtin" => theme::mix(p.accent, p.fg, 0.58),
                "number" | "constant" => tint(p.success),
                "string" => theme::mix(p.success, p.fg, 0.55),
                "type" => theme::mix(p.warning, p.fg, 0.55),
                "comment" => theme::mix(p.base, p.fg, 0.55),
                _ => return None,
            })
        };
        let table = view.buffer().tag_table();
        for name in TAGS {
            let Some(tag) = table.lookup(name) else { continue };
            let color = match &chosen {
                Some(t) => t.color(name),
                None => system(name),
            };
            tag.set_foreground_rgba(color.as_ref());
            let italic = name == "comment" && chosen.as_ref().is_some_and(|t| t.italic_comments);
            tag.set_style(gtk::pango::Style::Italic);
            tag.set_property("style-set", italic);
            let bold = matches!(name, "keyword" | "control" | "declaration")
                && chosen.as_ref().is_some_and(|t| t.bold_keywords);
            tag.set_weight(700);
            tag.set_property("weight-set", bold);
        }
        if let Ok(source) = view.buffer().downcast::<sourceview5::Buffer>() {
            let id = match &chosen {
                Some(t) => t.scheme_id(),
                None if luminance(&palette.base) < 0.5 => "Adwaita-dark".into(),
                None => "Adwaita".into(),
            };
            if let Some(scheme) = sourceview5::StyleSchemeManager::default().scheme(&id) {
                source.set_style_scheme(Some(&scheme));
            }
        }
    }
}

const SAMPLE: &str = "# Héros qui court et ramasse des pièces
extends Platformer2D
signal butin(total)
@export var vitesse: float = 1.5
var pieces = [0, 0, 0]

func _process(delta):
    if Input.is_action_pressed(\"droite\") and not $Hero.hurt:
        $Hero.position.x += vitesse * 2
        $Hero.play(\"marche\")
    elif pieces.size() >= 3:
        butin.emit(pieces[0])
        change_scene(\"victoire\")
    return
";

pub fn preferences(st: &Rc<Studio>, parent: &gtk::ApplicationWindow) {
    let win = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .destroy_with_parent(true)
        .title("Options de l’EDI")
        .default_width(560)
        .default_height(620)
        .build();
    let panel = col(12);
    panel.set_margin_top(18);
    panel.set_margin_bottom(18);
    panel.set_margin_start(18);
    panel.set_margin_end(18);
    win.set_child(Some(&panel));
    panel.append(&label("Éditeur de scripts GBS", "strong"));
    let choices = gtk::DropDown::from_strings(
        &st.style.names().iter().map(String::as_str).collect::<Vec<_>>(),
    );
    choices.set_enable_search(true);
    let initial = st.style.options.borrow().clone();
    let select_current = {
        let (st, choices) = (st.clone(), choices.clone());
        move || {
            let name = st.style.options.borrow().palette.clone();
            let at = st.style.names().iter().position(|n| *n == name).unwrap_or(0);
            choices.set_selected(at as u32);
        }
    };
    select_current();
    let sizes = gtk::StringList::new(&["Système"]);
    for i in 10..=30 {
        sizes.append(&format!("{i} px"));
    }
    let size = gtk::DropDown::new(Some(sizes), gtk::Expression::NONE);
    size.set_selected(initial.size.saturating_sub(9) as u32);
    for (title, choice) in [
        ("Thème de coloration", &choices),
        ("Taille du texte", &size),
    ] {
        let line = row(8);
        line.append(&label(title, "option-label"));
        line.append(&grow());
        line.append(choice);
        panel.append(&line);
    }
    let preview_view = sourceview5::View::builder()
        .monospace(true)
        .editable(false)
        .left_margin(12)
        .right_margin(12)
        .top_margin(12)
        .bottom_margin(12)
        .pixels_below_lines(4)
        .show_line_numbers(true)
        .highlight_current_line(true)
        .build();
    let preview: gtk::TextView = preview_view.clone().upcast();
    if let Ok(source) = preview.buffer().downcast::<sourceview5::Buffer>() {
        source.set_highlight_syntax(false);
        source.set_highlight_matching_brackets(true);
    }
    st.style.attach(&preview);
    preview.buffer().set_text(SAMPLE);
    highlight(&preview.buffer());
    if let Some(at) = preview.buffer().iter_at_line(8) {
        preview.buffer().place_cursor(&at);
    }
    panel.append(
        &gtk::ScrolledWindow::builder()
            .child(&preview)
            .min_content_height(300)
            .vexpand(true)
            .build(),
    );
    let note = label(
        "Appliqué à tous les scripts. Thèmes personnels : fichiers .json dans le dossier des thèmes, au format de l’exemple qui s’y trouve.",
        "muted",
    );
    note.set_wrap(true);
    note.set_xalign(0.);
    note.set_max_width_chars(60);
    panel.append(&note);
    let actions = row(6);
    let folder = gtk::Button::with_label("Dossier des thèmes");
    let reload = gtk::Button::with_label("Recharger");
    let reset = gtk::Button::with_label("Réglages système");
    let done = gtk::Button::with_label("Fermer");
    actions.append(&folder);
    actions.append(&reload);
    actions.append(&grow());
    actions.append(&reset);
    actions.append(&done);
    panel.append(&actions);
    let weak = win.downgrade();
    done.connect_clicked(move |_| {
        if let Some(w) = weak.upgrade() {
            w.close()
        }
    });
    let a = choices.clone();
    let b = size.clone();
    reset.connect_clicked(move |_| {
        a.set_selected(0);
        b.set_selected(0);
    });
    // Dossier des thèmes, avec un exemple à copier.
    let n = note.clone();
    folder.connect_clicked(move |_| {
        let dir = themes_dir();
        let example = dir.join("exemple.json.txt");
        let written = fs::create_dir_all(&dir).and_then(|_| {
            if example.exists() {
                return Ok(());
            }
            let mut sample: Vec<Theme> = serde_json::from_str(BUILTIN).unwrap_or_default();
            let mut t = sample.remove(0);
            t.name = "Mon thème".into();
            fs::write(&example, serde_json::to_vec_pretty(&t)?)
        });
        let uri = gtk::gio::File::for_path(&dir).uri();
        match written.map_err(|e| e.to_string()).and_then(|_| {
            gtk::gio::AppInfo::launch_default_for_uri(&uri, None::<&gtk::gio::AppLaunchContext>)
                .map_err(|e| e.to_string())
        }) {
            Ok(()) => n.set_text(&format!(
                "Copier exemple.json.txt en un fichier .json, le modifier, puis Recharger · {}",
                dir.display()
            )),
            Err(e) => n.set_text(&format!("Dossier des thèmes inaccessible · {e}")),
        }
    });
    let weak = Rc::downgrade(st);
    let restyle = {
        let preview = preview.clone();
        move |st: &Rc<Studio>| {
            st.style.css();
            st.style.apply(&preview);
            for view in st.scripts.borrow().values().filter_map(|v| v.upgrade()) {
                st.style.apply(&view);
            }
        }
    };
    let (r, choice, n, select) = (restyle.clone(), choices.clone(), note.clone(), select_current.clone());
    reload.connect_clicked(move |_| {
        let Some(st) = weak.upgrade() else { return };
        st.style.reload();
        let names = st.style.names();
        choice.set_model(Some(&gtk::StringList::new(
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
        )));
        select();
        r(&st);
        n.set_text(&format!("{} thèmes disponibles.", names.len() - 1));
    });
    let weak = Rc::downgrade(st);
    let update = move |choice: &gtk::DropDown, is_size: bool| {
        let Some(st) = weak.upgrade() else { return };
        let index = choice.selected() as usize;
        let names = st.style.names();
        let mut o = st.style.options.borrow_mut();
        if is_size {
            o.size = if index == 0 { 0 } else { (index + 9) as u8 };
        } else if let Some(name) = names.get(index) {
            o.palette = name.clone();
        }
        match o.save() {
            Ok(()) => note.set_text("Préférences enregistrées pour tous les projets."),
            Err(e) => note.set_text(&format!("Enregistrement impossible · {e}")),
        }
        drop(o);
        restyle(&st);
    };
    let change = update.clone();
    choices.connect_selected_notify(move |c| change(c, false));
    size.connect_selected_notify(move |c| update(c, true));
    win.present();
}

const CONTROL: [&str; 9] = ["if", "elif", "else", "for", "while", "return", "pass", "break", "continue"];
const DECLARATION: [&str; 6] = ["var", "func", "signal", "extends", "@export", "const"];
const KEYWORD: [&str; 4] = ["and", "or", "not", "in"];
const CONSTANT: [&str; 3] = ["true", "false", "null"];
const TYPE: [&str; 3] = ["bool", "int", "float"];
const BUILTIN_WORDS: [&str; 8] = [
    "Input", "Save", "self", "delta", "range", "change_scene", "fade_to_scene", "print",
];

// GTK offsets count Unicode characters, not UTF-8 bytes.
fn tokens(line: &str, mut emit: impl FnMut(&'static str, usize, usize)) {
    let chars: Vec<_> = line.chars().collect();
    let mut i = 0;
    let mut previous: Option<String> = None;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        let tag = match c {
            '#' => {
                emit("comment", start, chars.len());
                break;
            }
            '"' => {
                while i < chars.len() {
                    let next = chars[i];
                    i += 1;
                    if next == '"' {
                        break;
                    }
                    if next == '\\' && i < chars.len() {
                        i += 1;
                    }
                }
                "string"
            }
            '$' => {
                while i < chars.len()
                    && (matches!(chars[i], '_' | '/')
                        || chars[i].is_ascii_alphanumeric()
                        || (chars[i] == '.' && matches!(chars.get(i + 1), Some('/' | '.'))))
                {
                    i += 1;
                }
                "node"
            }
            '0'..='9' => {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                "number"
            }
            '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '!' | '&' | '|' => {
                while i < chars.len() && "+-*/%=<>!&|".contains(chars[i]) {
                    i += 1;
                }
                "operator"
            }
            'a'..='z' | 'A'..='Z' | '_' | '@' => {
                while i < chars.len() && (chars[i] == '_' || chars[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let w = word.as_str();
                let call = chars.get(i) == Some(&'(');
                let after_dot = start > 0 && chars[start - 1] == '.';
                let tag = if after_dot {
                    Some(if call { "function" } else { "member" })
                } else if matches!(previous.as_deref(), Some("func" | "signal" | "var" | "const")) {
                    Some("definition")
                } else if CONTROL.contains(&w) {
                    Some("control")
                } else if DECLARATION.contains(&w) {
                    Some("declaration")
                } else if KEYWORD.contains(&w) {
                    Some("keyword")
                } else if CONSTANT.contains(&w) {
                    Some("constant")
                } else if TYPE.contains(&w) || scene::TYPES.contains(&w) {
                    Some("type")
                } else if BUILTIN_WORDS.contains(&w) {
                    Some("builtin")
                } else if call {
                    Some("function")
                } else {
                    None
                };
                previous = Some(word);
                match tag {
                    Some(t) => t,
                    None => continue,
                }
            }
            _ => continue,
        };
        emit(tag, start, i);
    }
}
pub fn highlight(buf: &gtk::TextBuffer) {
    let (a, b) = buf.bounds();
    // Seules nos catégories : l’erreur, la recherche et les étiquettes de
    // GtkSourceView restent en place.
    for tag in TAGS {
        buf.remove_tag_by_name(tag, &a, &b);
    }
    let mut offset = 0;
    for line in buf.text(&a, &b, false).split('\n') {
        tokens(line, |tag, start, end| {
            buf.apply_tag_by_name(
                tag,
                &buf.iter_at_offset(offset + start as i32),
                &buf.iter_at_offset(offset + end as i32),
            )
        });
        offset += line.chars().count() as i32 + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(&'static str, String)> {
        let mut actual = vec![];
        tokens(line, |kind, a, b| {
            actual.push((kind, line.chars().skip(a).take(b - a).collect::<String>()))
        });
        actual
    }

    fn expect(line: &str, wanted: &[(&'static str, &str)]) {
        let wanted: Vec<_> = wanted.iter().map(|(k, v)| (*k, v.to_string())).collect();
        assert_eq!(kinds(line), wanted, "{line}");
    }

    #[test]
    fn syntax_ranges() {
        expect(
            "if $../Hero.play(\"été#\",12.5) >= 3: # fin",
            &[
                ("control", "if"),
                ("node", "$../Hero"),
                ("function", "play"),
                ("string", "\"été#\""),
                ("number", "12.5"),
                ("operator", ">="),
                ("number", "3"),
                ("comment", "# fin"),
            ],
        );
        expect(
            "@export var vitesse: float = 2",
            &[
                ("declaration", "@export"),
                ("declaration", "var"),
                ("definition", "vitesse"),
                ("type", "float"),
                ("operator", "="),
                ("number", "2"),
            ],
        );
        expect(
            "func _on_Hero_hurt(degats):",
            &[("declaration", "func"), ("definition", "_on_Hero_hurt")],
        );
        expect(
            "    $Hero.position.x += delta * vitesse",
            &[
                ("node", "$Hero"),
                ("member", "position"),
                ("member", "x"),
                ("operator", "+="),
                ("builtin", "delta"),
                ("operator", "*"),
            ],
        );
        expect("extends Platformer2D", &[("declaration", "extends"), ("type", "Platformer2D")]);
        expect(
            "return true and not Input.is_action_pressed(\"a\")",
            &[
                ("control", "return"),
                ("constant", "true"),
                ("keyword", "and"),
                ("keyword", "not"),
                ("builtin", "Input"),
                ("function", "is_action_pressed"),
                ("string", "\"a\""),
            ],
        );
        expect("x = pieces.size()", &[("operator", "="), ("function", "size")]);
    }

    #[test]
    fn themes_are_complete() {
        let all: Vec<Theme> = serde_json::from_str(BUILTIN).unwrap();
        assert!(all.len() >= 16);
        for t in &all {
            assert!(t.valid(), "{}", t.name);
            for tag in ["keyword", "control", "function", "node", "number", "string", "comment"] {
                assert!(t.color(tag).is_some(), "{} · {tag}", t.name);
            }
            let xml = t.scheme_xml();
            assert!(xml.contains(&format!("id=\"{}\"", t.scheme_id())));
            assert!(xml.contains("current-line"));
        }
        let mut names: Vec<_> = all.iter().map(|t| t.scheme_id()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all.len());
        let monokai = &all[0];
        assert_eq!(monokai.scheme_id(), "atelier-monokai");
        assert!(luminance(&monokai.base()) < 0.5);
        assert_eq!(hex(&monokai.color("type").unwrap()), "#66d9ef");
        let papier = all.iter().find(|t| t.name == "Papier").unwrap();
        assert!(luminance(&papier.base()) >= 0.5);
        // Couleurs voisines quand elles manquent.
        assert_eq!(papier.color("control"), papier.color("keyword"));
        assert_eq!(papier.color("constant"), papier.color("number"));
        assert_eq!(papier.color("member"), None);
    }

    #[test]
    fn personal_themes() {
        let t: Theme = serde_json::from_str(
            r##"{"name":"Ardoise","background":"#202020","foreground":"#dddddd","keyword":"#ff8800","type":"#88ccff"}"##,
        )
        .unwrap();
        assert!(t.valid());
        assert_eq!(hex(&t.color("type").unwrap()), "#88ccff");
        assert_eq!(t.color("string"), None);
        assert!(t.color("comment").is_some());
        let bad: Theme = serde_json::from_str(r##"{"name":"X","background":"rouge?","foreground":"#fff"}"##).unwrap();
        assert!(!bad.valid());
        let unnamed: Theme = serde_json::from_str(r##"{"background":"#000","foreground":"#fff"}"##).unwrap();
        assert!(!unnamed.valid());
        let odd = Theme { name: "A&B <c>".into(), background: "#000".into(), foreground: "#fff".into(), ..Default::default() };
        assert!(odd.scheme_xml().contains("name=\"A&amp;B &lt;c&gt;\""));
    }
}
