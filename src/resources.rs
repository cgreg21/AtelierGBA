//! Renommer ou supprimer une ressource depuis le panneau Projet, après un
//! aperçu des références modifiées.
use super::*;

fn extension(k: &str) -> &'static str {
    GROUPS.iter().find(|g| g.0 == k).map_or("scene", |g| g.2)
}

/// Ferme l’onglet `name` s’il est ouvert.
fn close_tab(st: &Studio, name: &str) -> bool {
    for i in 0..st.tabs.n_pages() {
        if st.tabs.nth_page(Some(i)).is_some_and(|p| p.widget_name() == name) {
            st.tabs.remove_page(Some(i));
            return true;
        }
    }
    false
}

/// Un renommage ou une suppression, avec les mises à jour de références
/// qu’il a entraînées : une seule opération à annuler ou rétablir.
pub struct Step {
    label: Option<String>,
    imported: Vec<String>,
    kind: &'static str,
    old: String,
    new: Option<String>,
    touched: Vec<String>,
    /// Points d’arrêt d’un script supprimé, rendus si la suppression est annulée.
    lines: Vec<i32>,
    before: Value,
    after: Value,
}

impl Step {
    fn describe(&self) -> String {
        if let Some(label) = &self.label {
            return label.clone();
        }
        match &self.new {
            Some(new) => format!("le renommage {} → {new}", self.old),
            None => format!("la suppression de {}", self.old),
        }
    }
}

/// Description de la prochaine opération de projet à annuler ou rétablir.
pub fn pending(st: &Studio, redo: bool) -> Option<String> {
    let stack = if redo { &st.project_redo } else { &st.project_undo };
    stack.borrow().last().map(Step::describe)
}

fn front_tab(st: &Studio) -> Option<String> {
    st.tabs
        .current_page()
        .and_then(|i| st.tabs.nth_page(Some(i)))
        .map(|p| p.widget_name().to_string())
}

fn select_tab(st: &Studio, name: &str) {
    for i in 0..st.tabs.n_pages() {
        if st.tabs.nth_page(Some(i)).is_some_and(|p| p.widget_name() == name) {
            st.tabs.set_current_page(Some(i));
        }
    }
}

fn move_breakpoints(st: &Studio, from: &str, to: Option<&str>) {
    let mut points = st.breakpoints.borrow_mut();
    let moved: Vec<_> = points.iter().filter(|(s, _)| s == from).cloned().collect();
    for (s, line) in moved {
        points.remove(&(s.clone(), line));
        if let Some(to) = to {
            points.insert((to.to_owned(), line));
        }
    }
}

/// Remplace le projet par `project`. Les onglets `touched` et celui de la
/// ressource `from` sont fermés puis rouverts, `from` sous le nom `to`, pour
/// qu’aucun éditeur ne réécrive l’ancien état. Leur historique local repart
/// de zéro ; l’opération reste annulable à l’échelle du projet.
fn swap(st: &Rc<Studio>, k: &'static str, from: &str, to: Option<&str>, touched: &[String], project: Value) {
    let current = front_tab(st);
    let own = !from.is_empty() && close_tab(st, from);
    let reopen: Vec<String> = touched.iter().filter(|t| close_tab(st, t)).cloned().collect();
    let palettes_changed = st.data.borrow()["tilesets"] != project["tilesets"];
    *st.data.borrow_mut() = project;
    if k == "script" {
        move_breakpoints(st, from, to);
    }
    st.dirty();
    st.refresh();
    for t in &reopen {
        let kind = if st.data.borrow()["scene"][t.as_str()].is_null() {
            "script"
        } else {
            "scene"
        };
        st.open(kind, t);
    }
    if let (true, Some(to)) = (own, to) {
        st.open(k, to);
    }
    if palettes_changed {
        world::refresh_palettes();
    }
    // Revenir à l’onglet qui était devant, sous son nouveau nom au besoin.
    if let Some(front) = current.map(|c| if c == from { to.unwrap_or("").to_owned() } else { c }) {
        select_tab(st, &front);
    }
}

/// Applique un plan et l’inscrit dans l’historique du projet.
fn apply(st: &Rc<Studio>, k: &'static str, old: &str, new: Option<&str>, plan: usages::Plan) {
    let count = plan.lines.len();
    let touched: Vec<String> = plan.touched.iter().cloned().collect();
    let before = st.data.borrow().clone();
    let after = plan.project.clone();
    let lines = if k == "script" && new.is_none() {
        st.breakpoints
            .borrow()
            .iter()
            .filter(|(s, _)| s == old)
            .map(|&(_, l)| l)
            .collect()
    } else {
        Vec::new()
    };
    swap(st, k, old, new, &touched, plan.project);
    st.project_redo.borrow_mut().clear();
    let mut undo = st.project_undo.borrow_mut();
    undo.push(Step {
        label: None,
        imported: vec![],
        kind: k,
        old: old.to_owned(),
        new: new.map(str::to_owned),
        touched,
        lines,
        before,
        after,
    });
    if undo.len() > 50 {
        undo.remove(0);
    }
    let refs = match count {
        0 => "aucune référence".to_owned(),
        1 => "1 référence mise à jour".to_owned(),
        n => format!("{n} références mises à jour"),
    };
    st.status.set_text(&match new {
        Some(new) => format!("{old} renommé en {new} · {refs} · Ctrl+Alt+Z pour annuler"),
        None => format!("{old} supprimé · {refs} · Ctrl+Alt+Z pour annuler"),
    });
}

/// Import atomique, annulable avec les autres opérations du projet.
pub(crate) fn imported(st: &Rc<Studio>, project: Value, names: Vec<String>, touched: Vec<String>) {
    let before = st.data.borrow().clone();
    let after = project.clone();
    swap(st, "sprite", "", None, &touched, project);
    st.project_redo.borrow_mut().clear();
    let mut undo = st.project_undo.borrow_mut();
    undo.push(Step {
        label: Some(
            if names.is_empty() {
                "la configuration du terrain"
            } else {
                "l’import de la planche"
            }
            .into(),
        ),
        imported: names,
        kind: "sprite",
        old: String::new(),
        new: None,
        touched,
        lines: vec![],
        before,
        after,
    });
    if undo.len() > 50 {
        undo.remove(0);
    }
}

struct Cutting {
    grid: sheet::Grid,
    cells: Vec<sheet::Cell>,
    excluded: std::collections::HashSet<(usize, usize)>,
    error: Option<String>,
}

mod dialog;
mod history;
mod picker;
mod sheet_window;
pub(crate) use self::dialog::dialog;
pub(crate) use self::history::restore;
use self::picker::surface;
pub(crate) use self::picker::{import_sheet, sheet_scenario};
use self::sheet_window::sheet_window;

mod animation_preview;
mod selection;
mod sheet_preview;
