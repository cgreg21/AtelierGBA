//! Éditeur de musique : tracker multipiste et multi-instrument, à la FastTracker 2.
//! Le morceau est exporté en XM et joué par Maxmod dans le jeu.
use super::*;
use crate::module::{self, Song, KEY_OFF, MAX_CHANNELS};
use gtk::cairo;
use std::time::Instant;

/// Champs d’une case : note et instrument, comme « C-4 01 ». Volume et effets sont retirés de la vue.
const FIELDS: [(f64, f64); 2] = [(0., 3.), (4., 2.)];
const CHARS: f64 = 7.;
const LH: f64 = 18.;
/// Clavier piano de FastTracker 2, par touche physique : même place en AZERTY et QWERTY.
const PIANO: [(u32, u8); 34] = [
    (52, 0),
    (39, 1),
    (53, 2),
    (40, 3),
    (54, 4),
    (55, 5),
    (42, 6),
    (56, 7),
    (43, 8),
    (57, 9),
    (44, 10),
    (58, 11),
    (59, 12),
    (46, 13),
    (60, 14),
    (47, 15),
    (61, 16),
    (24, 12),
    (11, 13),
    (25, 14),
    (12, 15),
    (26, 16),
    (27, 17),
    (14, 18),
    (28, 19),
    (15, 20),
    (29, 21),
    (16, 22),
    (30, 23),
    (31, 24),
    (18, 25),
    (32, 26),
    (19, 27),
    (33, 28),
];
/// Touche à gauche de 1 (² ou `) : relâcher la note.
const KEY_OFF_CODE: u32 = 49;

struct Ui {
    st: Rc<Studio>,
    history: Rc<tools::History>,
    song: RefCell<Song>,
    pos: Cell<usize>,
    row: Cell<usize>,
    ch: Cell<usize>,
    field: Cell<usize>,
    anchor: Cell<Option<(usize, usize)>>,
    inst: Cell<usize>,
    octave: Cell<u8>,
    step: Cell<usize>,
    mute: Cell<u32>,
    follow: Cell<bool>,
    clip: RefCell<Option<(usize, usize, Vec<[u8; 5]>)>>,
    area: gtk::DrawingArea,
    scroll: gtk::ScrolledWindow,
    orders: gtk::ListBox,
    instruments: gtk::ListBox,
    pattern_box: gtk::Box,
    props: gtk::Box,
    info: gtk::Label,
    spins: RefCell<Vec<(gtk::SpinButton, &'static str)>>,
    lock: Cell<bool>,
    player: audio_edit::Player,
    notes: audio_edit::Player,
    playing: Cell<Option<(usize, usize)>>,
    generation: Cell<u32>,
    cw: Cell<f64>,
    grab: Cell<drag::Grab>,
    grab_start: Cell<(usize, usize)>,
    grab_snap: RefCell<Option<Song>>,
    grab_moved: Cell<bool>,
}

pub fn page(st: &Rc<Studio>, name: &str) -> gtk::Box {
    let history = tools::History::new(st, "musique", name);
    let song = module::parse(&history.value()).unwrap_or_else(module::new_song);
    let area = gtk::DrawingArea::new();
    area.set_focusable(true);
    area.set_can_focus(true);
    let scroll = gtk::ScrolledWindow::builder()
        .child(&area)
        .hexpand(true)
        .vexpand(true)
        .build();
    let ui = Rc::new(Ui {
        st: st.clone(),
        history,
        song: RefCell::new(song),
        pos: Cell::new(0),
        row: Cell::new(0),
        ch: Cell::new(0),
        field: Cell::new(0),
        anchor: Cell::new(None),
        inst: Cell::new(1),
        octave: Cell::new(4),
        step: Cell::new(1),
        mute: Cell::new(0),
        follow: Cell::new(true),
        clip: RefCell::new(None),
        area,
        scroll,
        orders: gtk::ListBox::new(),
        instruments: gtk::ListBox::new(),
        pattern_box: col(4),
        props: col(4),
        info: label("", "hint"),
        spins: RefCell::new(vec![]),
        lock: Cell::new(false),
        player: audio_edit::Player::default(),
        notes: audio_edit::Player::default(),
        playing: Cell::new(None),
        generation: Cell::new(0),
        cw: Cell::new(8.),
        grab: Cell::new(drag::Grab::None),
        grab_start: Cell::new((0, 0)),
        grab_snap: RefCell::new(None),
        grab_moved: Cell::new(false),
    });
    ui.build(name)
}

impl Ui {
    // ------------------------------------------------------------ données

    // ------------------------------------------------------------ dessin

    // ------------------------------------------------------------ curseur

    // ------------------------------------------------------------ saisie

    // ------------------------------------------------------------ lecture

    // ------------------------------------------------------------ panneaux

    // ------------------------------------------------------------ construction
}

mod canvas;
mod drag;
mod instruments;
mod keyboard;
mod layout;
mod playback;
use self::layout::clear;
