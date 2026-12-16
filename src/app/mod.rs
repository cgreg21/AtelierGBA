//! Fenêtre principale et commandes du studio.
use super::*;

mod browser;
mod build;
mod emulator;
mod files;
mod folders;
mod navigation;
mod panels;
mod session;
mod tabs;
mod window;

pub(super) use self::emulator::emulator;
pub(super) use self::emulator::reveal;
pub(super) use self::navigation::file_label;
use self::navigation::files_toolbar;
pub(super) use self::navigation::go;
pub(super) use self::navigation::secondary_click;
pub(super) use self::navigation::transient_popover;
use self::panels::install_panels;
pub(super) use self::window::ui;
