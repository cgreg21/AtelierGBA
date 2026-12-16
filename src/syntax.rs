//! Coloration des scripts GBS : thèmes, schémas GtkSourceView générés
//! pour la marge, la ligne courante et la sélection, et analyse lexicale.
use super::*;
use gtk::gdk::RGBA;
use serde::{Deserialize, Serialize};

/// Catégories colorées, dans l’ordre des étiquettes du tampon.
pub const TAGS: [&str; 14] = [
    "keyword",
    "control",
    "declaration",
    "constant",
    "builtin",
    "type",
    "function",
    "definition",
    "member",
    "node",
    "number",
    "string",
    "comment",
    "operator",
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
            &self.line,
            &self.selection,
            &self.gutter,
            &self.keyword,
            &self.control,
            &self.declaration,
            &self.constant,
            &self.builtin,
            &self.types,
            &self.function,
            &self.definition,
            &self.member,
            &self.node,
            &self.number,
            &self.string,
            &self.comment,
            &self.operator,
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
}

#[derive(Clone, Serialize, Deserialize)]
struct Options {
    palette: String,
    size: u8,
}
pub struct Style {
    options: RefCell<Options>,
    themes: RefCell<Vec<Theme>>,
    provider: gtk::CssProvider,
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

const CONTROL: [&str; 12] = [
    "if", "elif", "else", "for", "while", "return", "pass", "break", "continue", "match", "in", "await",
];
const DECLARATION: [&str; 10] = [
    "var", "func", "signal", "extends", "@export", "@save", "const", "enum", "@onready", "@pool",
];
const KEYWORD: [&str; 4] = ["and", "or", "not", "in"];
const CONSTANT: [&str; 3] = ["true", "false", "null"];
const TYPE: [&str; 7] = ["bool", "int", "float", "String", "Array", "Dictionary", "Vector2"];
const BUILTIN_WORDS: [&str; 8] = [
    "Input",
    "Save",
    "self",
    "delta",
    "range",
    "change_scene",
    "fade_to_scene",
    "print",
];

// GTK offsets count Unicode characters, not UTF-8 bytes.

#[cfg(test)]
mod tests;

mod preferences;
mod scheme;
mod tokens;

pub(crate) use self::scheme::themes_dir;

pub(crate) use self::preferences::preferences;
pub(crate) use self::tokens::highlight;
#[cfg(test)]
use self::tokens::tokens;
