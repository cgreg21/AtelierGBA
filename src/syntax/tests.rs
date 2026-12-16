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
    expect(
        "extends Platformer2D",
        &[("declaration", "extends"), ("type", "Platformer2D")],
    );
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
    let odd = Theme {
        name: "A&B <c>".into(),
        background: "#000".into(),
        foreground: "#fff".into(),
        ..Default::default()
    };
    assert!(odd.scheme_xml().contains("name=\"A&amp;B &lt;c&gt;\""));
}
