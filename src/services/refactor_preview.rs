//! Aperçu textuel des renommages de scripts, sans interface.
use crate::refs;

pub(crate) fn preview(changes: &refs::Changes) -> String {
    let mut lines = vec![];
    for c in changes {
        for (i, (a, b)) in c.before.lines().zip(c.after.lines()).enumerate() {
            if a != b {
                lines.push(format!(
                    "{}.gbs · ligne {}\n− {}\n+ {}",
                    c.name,
                    i + 1,
                    a.trim(),
                    b.trim()
                ));
            }
        }
    }
    if lines.is_empty() {
        "Aucune référence à modifier dans les scripts attachés.".into()
    } else {
        lines.join("\n\n")
    }
}
