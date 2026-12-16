//! Commandes d’édition de l’éditeur GBS qui complètent GtkSourceView :
//! retrait après `return`, commentaires, duplication, paires automatiques et
//! recherche. GtkSourceView gère déjà l’indentation par Tab, le Retour arrière,
//! le déplacement de lignes et les parenthèses correspondantes. Les
//! transformations de texte sont des fonctions pures, testées sans GTK.

use gtk::{gdk, prelude::*};

pub(crate) use crate::services::text_edit::*;










/// Lignes concernées par une commande : celles de la sélection, ou celle du
/// curseur. Une sélection qui finit en début de ligne n’inclut pas cette ligne.
fn line_span(buf: &gtk::TextBuffer) -> (i32, i32, bool) {
    match buf.selection_bounds() {
        Some((a, b)) => {
            let last = if b.line_offset() == 0 && b.line() > a.line() {
                b.line() - 1
            } else {
                b.line()
            };
            (a.line(), last, true)
        }
        None => {
            let line = buf.iter_at_offset(buf.cursor_position()).line();
            (line, line, false)
        }
    }
}

fn line_bounds(buf: &gtk::TextBuffer, first: i32, last: i32) -> Option<(gtk::TextIter, gtk::TextIter)> {
    let start = buf.iter_at_line(first)?;
    let mut end = buf.iter_at_line(last)?;
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    Some((start, end))
}

/// Remplace les lignes `first..=last` par `f(texte)`, en une seule action
/// annulable. Garde la sélection des lignes, ou la colonne du curseur décalée
/// de la variation de longueur de sa ligne.
fn rewrite(buf: &gtk::TextBuffer, first: i32, last: i32, selected: bool, f: impl Fn(&str) -> String) {
    let Some((mut start, mut end)) = line_bounds(buf, first, last) else {
        return;
    };
    let cursor = buf.iter_at_offset(buf.cursor_position());
    let (line, col) = (cursor.line(), cursor.line_offset());
    let before = buf.text(&start, &end, false).to_string();
    let after = f(&before);
    if after == before {
        return;
    }
    let width = |text: &str, l: i32| {
        text.split('\n')
            .nth((l - first) as usize)
            .map_or(0, |s| s.chars().count() as i32)
    };
    let delta = width(&after, line) - width(&before, line);
    buf.begin_user_action();
    buf.delete(&mut start, &mut end);
    let mut at = buf.iter_at_line(first).unwrap_or_else(|| buf.end_iter());
    buf.insert(&mut at, &after);
    buf.end_user_action();
    let count = after.split('\n').count() as i32;
    if selected {
        if let Some((a, b)) = line_bounds(buf, first, first + count - 1) {
            buf.select_range(&a, &b);
        }
    } else if let Some(it) = buf.iter_at_line_offset(line, (col + delta).max(0)) {
        buf.place_cursor(&it);
    }
}

/// Traite une touche de l’éditeur. Renvoie vrai si elle a été consommée.
pub fn handle(view: &gtk::TextView, key: gdk::Key, mods: gdk::ModifierType) -> bool {
    let buf = view.buffer();
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = mods.contains(gdk::ModifierType::ALT_MASK);
    let cursor = buf.iter_at_offset(buf.cursor_position());
    let mut line_start = cursor;
    line_start.set_line_offset(0);
    let before = buf.text(&line_start, &cursor, false).to_string();
    let next = {
        let c = cursor.char();
        (c != '\0').then_some(c)
    };
    let (first, last, selected) = line_span(&buf);
    match key {
        gdk::Key::Return | gdk::Key::KP_Enter if mods.is_empty() && !selected => {
            buf.insert_at_cursor(&format!("\n{}", " ".repeat(enter_indent(&before))));
            view.scroll_mark_onscreen(&buf.get_insert());
            true
        }
        gdk::Key::slash | gdk::Key::colon | gdk::Key::KP_Divide if ctrl => {
            rewrite(&buf, first, last, selected, toggle_comment);
            true
        }
        gdk::Key::d | gdk::Key::D if ctrl && !alt => {
            let Some((start, end)) = line_bounds(&buf, first, last) else {
                return true;
            };
            let block = buf.text(&start, &end, false).to_string();
            let mut at = end;
            buf.begin_user_action();
            buf.insert(&mut at, &format!("\n{block}"));
            buf.end_user_action();
            true
        }
        _ if !ctrl && !alt => {
            let Some(c) = key.to_unicode() else { return false };
            // Sauter par-dessus un fermant déjà présent.
            if matches!(c, ')' | ']' | '"') && next == Some(c) && !selected {
                let mut it = cursor;
                it.forward_char();
                buf.place_cursor(&it);
                return true;
            }
            let Some(close) = closing(c) else { return false };
            if let Some((a, b)) = buf.selection_bounds() {
                // Entourer la sélection.
                let inner = buf.text(&a, &b, false).to_string();
                let (mut a, mut b) = (a, b);
                buf.begin_user_action();
                buf.delete(&mut a, &mut b);
                buf.insert(&mut a, &format!("{c}{inner}{close}"));
                buf.end_user_action();
                return true;
            }
            // Un guillemet ferme une chaîne ouverte au lieu d’en ouvrir une.
            let open_quotes = before.chars().filter(|q| *q == '"').count();
            if c == '"' && open_quotes % 2 == 1 {
                return false;
            }
            if !autoclose_before(next) {
                return false;
            }
            buf.begin_user_action();
            buf.insert_at_cursor(&format!("{c}{close}"));
            buf.end_user_action();
            let mut it = buf.iter_at_offset(buf.cursor_position());
            it.backward_char();
            buf.place_cursor(&it);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indentation_after_enter() {
        assert_eq!(enter_indent("    if a: # test"), 8);
        assert_eq!(enter_indent("        return x"), 4);
        assert_eq!(enter_indent("    pass"), 0);
        assert_eq!(enter_indent("    points += 1"), 4);
        assert_eq!(enter_indent("    returned = 1"), 4);
    }

    #[test]
    fn comments() {
        let src = "    a = 1\n\n        b = 2";
        let on = toggle_comment(src);
        assert_eq!(on, "    # a = 1\n\n    #     b = 2");
        assert_eq!(toggle_comment(&on), "    a = 1\n\n        b = 2");
        assert_eq!(toggle_comment("#x\n# y"), "x\ny");
        assert_eq!(toggle_comment("\n"), "\n");
    }

    #[test]
    fn pairs() {
        assert_eq!(closing('('), Some(')'));
        assert_eq!(closing('a'), None);
        assert!(autoclose_before(None));
        assert!(autoclose_before(Some(')')));
        assert!(!autoclose_before(Some('a')));
    }

    #[test]
    fn searching() {
        let text = "Score = score + 1\nécran = ÉCRAN";
        assert_eq!(occurrences(text, "score"), vec![0, 8]);
        assert_eq!(occurrences(text, "écran"), vec![18, 26]);
        assert_eq!(occurrences("ab", "abc"), Vec::<usize>::new());
        assert_eq!(occurrences("ab", ""), Vec::<usize>::new());
        let found = [2, 10, 20];
        assert_eq!(pick(&found, 10, Seek::Here), Some(10));
        assert_eq!(pick(&found, 10, Seek::Next), Some(20));
        assert_eq!(pick(&found, 20, Seek::Next), Some(2));
        assert_eq!(pick(&found, 2, Seek::Previous), Some(20));
        assert_eq!(pick(&[], 0, Seek::Next), None);
        assert_eq!(goto_line(":12"), Some(12));
        assert_eq!(goto_line(": 3 "), Some(3));
        assert_eq!(goto_line(":0"), None);
        assert_eq!(goto_line("12"), None);
    }
}
