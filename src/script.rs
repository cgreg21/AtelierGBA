// Only validated identifiers, typed expressions and known calls are emitted as C++.
use crate::scene::{id, order, text};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
#[derive(Clone, Copy, PartialEq)]
enum Ty {
    Num,
    Bool,
    /// Chaîne de 40 caractères au plus (`atelier_text`).
    Str,
    /// Tableaux de taille variable ou paramètres tableaux, de nombres ou de booléens.
    NumArr,
    BoolArr,
    /// Référence à un nœud (`Node*`), et tableau de références.
    NodeRef,
    NodeArr,
    /// Vector2 (`atelier_vec`), tableaux de vecteurs et de textes.
    Vec2,
    VecArr,
    StrArr,
}
/// Exemplaires par défaut d’une scène préchargée.
pub const POOL: usize = 4;
/// Capacité d’un tableau `Array[...]`.
const LIST_MAX: usize = 32;
/// Où vit un tableau : taille fixe (1.0), taille variable, ou paramètre.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fixed,
    List,
    Param,
}
use Ty::*;
type Expr = (String, Ty);
/// Signature of a function defined in the script.
#[derive(Clone, Default)]
struct Function {
    params: Vec<Ty>,
    ret: Option<Ty>,
    /// Valeur par défaut (C++) de chaque paramètre, en fin de liste.
    defaults: Vec<Option<String>>,
    /// La fonction s’appelle elle-même : elle se reçoit en premier argument.
    recursive: bool,
}
/// Fonction définie plus bas dans le script : ses paramètres en texte, son retour
/// annoncé par `->`, et si son corps renvoie une valeur.
#[derive(Clone)]
struct Later {
    args: String,
    declared: Option<Option<Ty>>,
    valued: bool,
}
/// Fonction du script avec `await` : ses paramètres et les lignes de son corps.
struct Waiting {
    args: String,
    body: Vec<usize>,
}
/// Appels imbriqués permis à une fonction récursive, pour la pile de la GBA.
pub const MAX_DEPTH: usize = 64;
/// Largest fixed-size array, like the bound of `range`.
const MAX_ARRAY: usize = 128;
/// Placeholder for the return type of the function being compiled, known at its end.
const RET: &str = "@RET@";
struct Context<'a> {
    p: &'a Value,
    nodes: &'a Value,
    owner: &'a str,
    vars: HashMap<String, Ty>,
    arrays: HashMap<String, (Ty, usize)>,
    process: bool,
    functions: HashMap<String, Function>,
    custom: HashMap<String, usize>,
    params: Vec<(String, Ty)>,
    /// Paramètres conservés pour les étapes d’un récepteur qui attend.
    waiting_receiver: Option<String>,
    /// Boucles visibles : niveau du corps, nom, expression C++ et type.
    loops: Vec<(usize, String, String, Ty)>,
    /// Variables locales visibles : profondeur de déclaration, nom, type.
    locals: Vec<(usize, String, Ty)>,
    /// Constantes et valeurs d’enum : nom (ou `Enum.NOM`) → expression C++.
    consts: HashMap<String, (String, Ty)>,
    /// Niveaux des corps de for et while, pour break et continue.
    breakable: Vec<usize>,
    /// match ouverts : niveau des motifs, variable C++, type, motifs vus, `_` vu.
    matches: Vec<(usize, String, Ty, usize, bool)>,
    counter: usize,
    /// Dictionnaires à clés fixes : nom → (clé, type) ; une variable C++ par clé.
    dicts: HashMap<String, Vec<(String, Ty)>>,
    /// Références fixes : `@onready var hero = $Hero` jamais réaffectée → nœud.
    aliases: HashMap<String, String>,
    /// Noms réaffectés quelque part dans le script.
    reassigned: std::collections::HashSet<String>,
    /// Scènes préchargées : nom → expression C++ qui prend un exemplaire libre.
    preloaded: HashMap<String, String>,
    /// connect et disconnect : (clé, nœud, signal, fonction, ligne).
    connections: Vec<(String, String, String, String, usize)>,
    /// Fonction en cours de compilation, pour qu’elle puisse s’appeler elle-même.
    current: Option<(String, Function)>,
    /// La fonction en cours s’est appelée elle-même.
    recursion: std::cell::Cell<bool>,
    /// Fonctions définies plus bas, et celles déjà appelées avant leur définition.
    later: HashMap<String, Later>,
    forward: std::cell::RefCell<std::collections::BTreeSet<String>>,
    /// Return type seen in the current function: `Some(None)` for a bare `return`.
    ret: Option<Option<Ty>>,
    /// The current function may return a value (custom functions, not signal receivers).
    value_fn: bool,
    /// Variables `@save(N)` of this script and their slot.
    saved: HashMap<String, usize>,
    /// Slots declared with `@save` anywhere in the project.
    slots: BTreeMap<usize, (String, bool)>,
}
/// Emplacements de sauvegarde ouverts par `Save.load(n, "scène")`.
pub const SAVE_SLOTS: usize = 3;
/// Fonctions intégrées de GBS inspirées de GDScript.
const BUILTINS: [&str; 23] = [
    "abs",
    "sign",
    "min",
    "max",
    "clamp",
    "floor",
    "ceil",
    "round",
    "int",
    "float",
    "lerp",
    "randi_range",
    "randf",
    "print",
    "randomize",
    "str",
    "len",
    "preload",
    "get_node",
    "get_parent",
    "is_instance_valid",
    "add_child",
    "Vector2",
];

type LineError<'a> = &'a dyn Fn(&str) -> String;

struct FunctionScope<'a> {
    events: &'a [String],
    receivers: &'a std::collections::HashSet<String>,
    funcs: &'a mut [bool; 2],
    header: &'a mut String,
    helper: &'a mut String,
    decl: &'a mut String,
    signals: &'a mut String,
    rkey: &'a mut String,
    active: &'a mut Option<(String, Vec<Ty>)>,
}

struct BlockScope<'a> {
    level: &'a mut usize,
    pending: &'a mut bool,
    blocks: &'a mut Vec<bool>,
}

#[cfg(test)]
mod parameters_tests;

mod actions;
mod awaits;
mod builtins;
mod calls;
mod collections;
mod compiler;
mod declarations;
mod events;
mod expressions;
mod functions;
mod parsing;
mod statements;
mod types;
mod variables;
use self::awaits::later_functions;
#[cfg(test)]
use self::awaits::rename;
use self::types::{arr_of, elem_of, is_arr, last_dot, node_type};
pub(crate) use self::types::{preload_decl, preloads};

pub(crate) use self::awaits::{inline_awaits, waiting_receivers};

pub(crate) use self::parsing::uses_text;
use self::parsing::{
    array_items, balanced, cpp_type, fallback, finish_function, invocation, list_annotation, split_list,
    subscript, text_literal,
};

pub(crate) use self::compiler::compile_mode;
use self::declarations::declaration;
use self::events::{arguments, await_condition, literal, parameters, reassigned, scene_change, signature};
pub(crate) use self::events::{
    arrival_index, compile, declared, event_args, event_names, exports, scene_changes, signatures, traced,
    variable_names,
};
use self::functions::begin_function;
use self::statements::{control_flow, statement};
use self::variables::{
    annotation, call, find_top, plain_func, quoted, save_decl, save_index, slot_index, split_op, typed_parameters,
};
pub(crate) use self::variables::{save_usage, saved, uses_slots, var_body, var_name};

impl<'a> Context<'a> {
    fn new(p: &'a Value, nodes: &'a Value, owner: &'a str, src: &str) -> Self {
        Self {
            p,
            nodes,
            owner,
            vars: HashMap::new(),
            arrays: HashMap::new(),
            process: false,
            functions: HashMap::new(),
            custom: HashMap::new(),
            params: vec![],
            waiting_receiver: None,
            loops: vec![],
            locals: vec![],
            consts: HashMap::new(),
            breakable: vec![],
            matches: vec![],
            counter: 0,
            dicts: HashMap::new(),
            aliases: HashMap::new(),
            reassigned: reassigned(src),
            preloaded: HashMap::new(),
            connections: vec![],
            current: None,
            recursion: std::cell::Cell::new(false),
            later: later_functions(src),
            forward: Default::default(),
            ret: None,
            value_fn: false,
            saved: HashMap::new(),
            slots: saved(p).unwrap_or_default(),
        }
    }
}
