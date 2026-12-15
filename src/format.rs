//! Version du format de `projet.json` et migrations.
//!
//! Un projet sans clé `format` est au format 1 (Atelier GBA 1.0 et 1.1).
//! Une étape compatible, que l’ancienne version de l’EDI sait encore lire,
//! s’applique à l’ouverture et s’écrit au prochain enregistrement. Une étape
//! incompatible n’est jamais appliquée sur place : l’EDI crée une copie
//! migrée avec un rapport. Un projet plus récent que l’EDI est refusé.
use serde_json::Value;

/// Format écrit par cette version de l’EDI.
pub const VERSION: u64 = 3;

/// Une étape : passe du format `from` à `from + 1` et décrit ce qu’elle a fait.
struct Step {
    from: u64,
    /// L’ancienne version de l’EDI lit encore le résultat.
    compatible: bool,
    describe: &'static str,
    apply: fn(&mut Value),
}

static STEPS: [Step; 2] = [
    Step {
        from: 1,
        compatible: true,
        describe: "Format numéroté : ajout de la clé \"format\", aucune donnée modifiée.",
        apply: |p| {
            p["format"] = Value::from(2);
        },
    },
    Step {
        from: 2,
        compatible: true,
        describe: "Sprites de taille libre : les sprites 16 × 16 restent des tableaux, inchangés.",
        apply: |p| {
            p["format"] = Value::from(3);
        },
    },
];

/// Format déclaré par un projet.
pub fn version(p: &Value) -> Result<u64, String> {
    match &p["format"] {
        Value::Null => Ok(1),
        v => match v.as_u64() {
            Some(n) if (1..=VERSION).contains(&n) => Ok(n),
            Some(n) if n > VERSION => Err(format!(
                "Ce projet est au format {n}, créé par une version plus récente d’Atelier GBA. \
                 Cette version lit jusqu’au format {VERSION}. Mettre l’EDI à jour pour l’ouvrir."
            )),
            _ => Err(format!("Numéro de format illisible : {v}")),
        },
    }
}

/// Le projet doit-il être migré avant d’être modifié ?
pub fn outdated(p: &Value) -> bool {
    version(p).is_ok_and(|v| v < VERSION)
}

/// Une étape incompatible attend : l’ouverture passe par une copie migrée.
pub fn needs_copy(p: &Value) -> bool {
    pending(p).is_some_and(|steps| steps.iter().any(|s| !s.compatible))
}

fn pending(p: &Value) -> Option<Vec<&'static Step>> {
    let from = version(p).ok()?;
    Some(STEPS.iter().filter(|s| s.from >= from).collect())
}

/// Résultat d’une migration.
#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub from: u64,
    pub to: u64,
    pub steps: Vec<String>,
    pub unresolved: Vec<String>,
}

impl Report {
    pub fn text(&self, source: &str, copy: &str) -> String {
        let mut out = format!(
            "Migration du projet {source} · format {} → {}\nCopie migrée : {copy}\nL’original n’a pas été modifié.\n\nÉtapes\n",
            self.from, self.to
        );
        for s in &self.steps {
            out += &format!("  · {s}\n");
        }
        if self.unresolved.is_empty() {
            out += "\nRéférences : toutes résolues.\n";
        } else {
            out += &format!("\nRéférences non résolues ({})\n", self.unresolved.len());
            for u in &self.unresolved {
                out += &format!("  · {u}\n");
            }
            out += "Elles existaient déjà avant la migration ; F4 et le panneau Problèmes les signalent aussi.\n";
        }
        out
    }
}

/// Applique les étapes jusqu’au format courant, sur une copie.
pub fn migrate(p: &Value) -> Result<(Value, Report), String> {
    let from = version(p)?;
    let mut out = p.clone();
    let mut steps = vec![];
    let mut at = from;
    while at < VERSION {
        let step = STEPS
            .iter()
            .find(|s| s.from == at)
            .ok_or(format!("Aucune migration depuis le format {at}"))?;
        (step.apply)(&mut out);
        steps.push(format!("{} → {} · {}", at, at + 1, step.describe));
        at += 1;
    }
    let unresolved = unresolved(&out);
    Ok((out, Report { from, to: VERSION, steps, unresolved }))
}

/// Références vers ce qui n’existe pas : scripts, ressources, sources
/// d’instance, scène initiale, destinations de `change_scene`.
pub fn unresolved(p: &Value) -> Vec<String> {
    let mut found = vec![];
    let resource = |name: &str| ["sprite", "son", "musique"].iter().any(|k| !p[*k][name].is_null());
    let scenes = p["scene"].as_object();
    if let Some(scenes) = scenes {
        let start = p["start"].as_str().unwrap_or("");
        if !scenes.contains_key(start) {
            found.push(format!("Scène initiale « {start} » absente"));
        }
        for (scene, nodes) in scenes {
            for (n, v) in nodes.as_object().into_iter().flatten() {
                let script = v["script"].as_str().unwrap_or("");
                if !script.is_empty() && p["script"][script].is_null() {
                    found.push(format!("{scene}/{n} · script « {script} » absent"));
                }
                let asset = v["asset"].as_str().unwrap_or("");
                if !asset.is_empty() && !resource(asset) {
                    found.push(format!("{scene}/{n} · ressource « {asset} » absente"));
                }
                if let Some(source) = v["instance"].as_str() {
                    if !scenes.contains_key(source) {
                        found.push(format!("{scene}/{n} · scène source « {source} » absente"));
                    }
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        for (target, arrival, _) in crate::script::scene_changes(p) {
            if !scenes.contains_key(&target) {
                if seen.insert(target.clone()) {
                    found.push(format!("change_scene vers « {target} », scène absente"));
                }
            } else if let Some(a) = arrival {
                if p["scene"][&target][&a].is_null() && seen.insert(format!("{target}/{a}")) {
                    found.push(format!("change_scene vers {target}/{a}, point d’arrivée absent"));
                }
            }
        }
    }
    found
}

/// Nom libre pour la copie migrée d’un projet : `nom_f2`, `nom_f2_2`…
pub fn copy_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '_' })
        .collect();
    let base = if base.starts_with(|c: char| c.is_ascii_lowercase()) {
        base
    } else {
        format!("p{base}")
    };
    let suffix = format!("_f{VERSION}");
    let stem: String = base.chars().take(24 - suffix.len() - 3).collect();
    let first = format!("{stem}{suffix}");
    if !taken(&first) {
        return first;
    }
    (2..100)
        .map(|i| format!("{stem}{suffix}_{i}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| format!("{stem}{suffix}_x"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(name: &str) -> Value {
        let text = match name {
            "relais" => include_str!("../templates/relais.json"),
            "patrouille" => include_str!("../templates/patrouille.json"),
            _ => include_str!("../templates/sommet.json"),
        };
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn versions() {
        let mut p = template("relais");
        assert_eq!(version(&p), Ok(1));
        assert!(outdated(&p));
        // 1 → 2 ne fait que numéroter : pas besoin de copie.
        assert!(!needs_copy(&p));
        p["format"] = VERSION.into();
        assert_eq!(version(&p), Ok(VERSION));
        assert!(!outdated(&p));
        p["format"] = (VERSION + 1).into();
        assert!(version(&p).unwrap_err().contains("plus récente"));
        assert!(!outdated(&p));
        p["format"] = "deux".into();
        assert!(version(&p).is_err());
        p["format"] = 0.into();
        assert!(version(&p).is_err());
    }

    #[test]
    fn migration_keeps_data_and_the_original() {
        for name in ["relais", "patrouille", "sommet"] {
            let p = template(name);
            let before = p.clone();
            let (q, report) = migrate(&p).unwrap();
            assert_eq!(p, before, "{name} : l’original ne change pas");
            assert_eq!(version(&q), Ok(VERSION));
            assert_eq!((report.from, report.to, report.steps.len()), (1, VERSION, 2));
            assert!(report.unresolved.is_empty(), "{name} : {:?}", report.unresolved);
            // Seule la clé format diffère, et le code produit est identique.
            let mut back = q.clone();
            back.as_object_mut().unwrap().remove("format");
            assert_eq!(back, p);
            assert_eq!(crate::project::code(&q), crate::project::code(&p));
            // Les validations de chargement acceptent le format courant.
            assert!(crate::recovery::parse(&serde_json::to_vec(&q).unwrap()).is_ok());
            // Une seconde migration ne fait rien.
            let (again, r2) = migrate(&q).unwrap();
            assert_eq!(again, q);
            assert!(r2.steps.is_empty());
        }
    }

    #[test]
    fn report_lists_broken_references() {
        let mut p = template("patrouille");
        let node = p["scene"]["jardin"].as_object().unwrap().keys().next().unwrap().clone();
        p["scene"]["jardin"][&node]["script"] = "fantome".into();
        p["scene"]["jardin"][&node]["asset"] = "image_perdue".into();
        p["start"] = "nulle_part".into();
        p["script"]["partie"] = format!(
            "{}\nfunc _on_rien():\n    change_scene(\"ailleurs\")\n",
            p["script"]["partie"].as_str().unwrap()
        )
        .into();
        let (_, report) = migrate(&p).unwrap();
        let all = report.unresolved.join("\n");
        assert!(all.contains("script « fantome » absent"), "{all}");
        assert!(all.contains("ressource « image_perdue » absente"), "{all}");
        assert!(all.contains("Scène initiale « nulle_part » absente"), "{all}");
        assert!(all.contains("« ailleurs »"), "{all}");
        let text = report.text("patrouille", "patrouille_f2");
        assert!(text.contains(&format!("format 1 → {VERSION}")) && text.contains("Références non résolues (4)"));
    }

    #[test]
    fn copy_names() {
        let f = format!("_f{VERSION}");
        assert_eq!(copy_name("sommet", |_| false), format!("sommet{f}"));
        assert_eq!(copy_name("Orbite", |_| false), format!("orbite{f}"));
        assert_eq!(copy_name("sommet", |n| n == format!("sommet{f}")), format!("sommet{f}_2"));
        let long = copy_name("un_nom_de_projet_vraiment_long", |_| false);
        assert!(long.len() <= 24 && long.ends_with(&f));
        assert!(crate::project::valid(&long));
        assert!(crate::project::valid(&copy_name("1jeu", |_| false)));
    }
}
