use super::*;
/// Annule (`redo` faux) ou rétablit le dernier renommage ou la dernière
/// suppression de ressource, quel que soit l’onglet ouvert. Refuse si le
/// projet a changé depuis : il faut d’abord annuler ces modifications dans
/// leurs éditeurs. Une modification après annulation efface le rétablissement.
pub fn restore(st: &Rc<Studio>, redo: bool) -> bool {
    let (src, dst) = if redo {
        (&st.project_redo, &st.project_undo)
    } else {
        (&st.project_undo, &st.project_redo)
    };
    let Some(step) = src.borrow_mut().pop() else {
        st.status.set_text(if redo {
            "Aucune opération de projet à rétablir"
        } else {
            "Aucune opération de projet à annuler"
        });
        return false;
    };
    let expected = if redo { &step.before } else { &step.after };
    if *st.data.borrow() != *expected {
        let what = step.describe();
        if redo {
            // Le projet a divergé : la branche de rétablissement n’a plus de sens.
            src.borrow_mut().clear();
            st.status.set_text(&format!(
                "Projet modifié depuis l’annulation · rétablir {what} n’est plus possible"
            ));
        } else {
            st.status.set_text(&format!(
                "Projet modifié depuis {what} · annuler d’abord ces modifications"
            ));
            src.borrow_mut().push(step);
        }
        return false;
    }
    let (from, to, target) = if redo {
        (step.old.as_str(), step.new.as_deref(), step.after.clone())
    } else {
        (
            step.new.as_deref().unwrap_or(""),
            Some(step.old.as_str()),
            step.before.clone(),
        )
    };
    if !redo {
        for name in &step.imported {
            close_tab(st, name);
        }
    }
    if redo || step.new.is_some() {
        swap(st, step.kind, from, to, &step.touched, target);
    } else {
        // Annuler une suppression : rien à fermer, la ressource revient.
        swap(st, step.kind, "", None, &step.touched, target);
        st.breakpoints
            .borrow_mut()
            .extend(step.lines.iter().map(|&l| (step.old.clone(), l)));
    }
    st.status.set_text(&format!(
        "{} {} · Ctrl+Alt+{}Z",
        if redo { "Rétabli :" } else { "Annulé :" },
        step.describe(),
        if redo { "" } else { "Maj+" }
    ));
    dst.borrow_mut().push(step);
    true
}
