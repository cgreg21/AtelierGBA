use super::*;
pub(super) fn tokens(line: &str, mut emit: impl FnMut(&'static str, usize, usize)) {
    let chars: Vec<_> = line.chars().collect();
    let mut i = 0;
    let mut previous: Option<String> = None;
    while i < chars.len() {
        let start = i;
        let c = chars[i];
        i += 1;
        let tag = match c {
            '#' => {
                emit("comment", start, chars.len());
                break;
            }
            '"' => {
                while i < chars.len() {
                    let next = chars[i];
                    i += 1;
                    if next == '"' {
                        break;
                    }
                    if next == '\\' && i < chars.len() {
                        i += 1;
                    }
                }
                "string"
            }
            '$' => {
                while i < chars.len()
                    && (matches!(chars[i], '_' | '/')
                        || chars[i].is_ascii_alphanumeric()
                        || (chars[i] == '.' && matches!(chars.get(i + 1), Some('/' | '.'))))
                {
                    i += 1;
                }
                "node"
            }
            '0'..='9' => {
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit()) {
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                "number"
            }
            '+' | '-' | '*' | '/' | '%' | '=' | '<' | '>' | '!' | '&' | '|' => {
                while i < chars.len() && "+-*/%=<>!&|".contains(chars[i]) {
                    i += 1;
                }
                "operator"
            }
            'a'..='z' | 'A'..='Z' | '_' | '@' => {
                while i < chars.len() && (chars[i] == '_' || chars[i].is_ascii_alphanumeric()) {
                    i += 1;
                }
                let word: String = chars[start..i].iter().collect();
                let w = word.as_str();
                let call = chars.get(i) == Some(&'(');
                let after_dot = start > 0 && chars[start - 1] == '.';
                let tag = if after_dot {
                    Some(if call { "function" } else { "member" })
                } else if matches!(previous.as_deref(), Some("func" | "signal" | "var" | "const")) {
                    Some("definition")
                } else if CONTROL.contains(&w) {
                    Some("control")
                } else if DECLARATION.contains(&w) {
                    Some("declaration")
                } else if KEYWORD.contains(&w) {
                    Some("keyword")
                } else if CONSTANT.contains(&w) {
                    Some("constant")
                } else if TYPE.contains(&w) || scene::TYPES.contains(&w) {
                    Some("type")
                } else if BUILTIN_WORDS.contains(&w) {
                    Some("builtin")
                } else if call {
                    Some("function")
                } else {
                    None
                };
                previous = Some(word);
                match tag {
                    Some(t) => t,
                    None => continue,
                }
            }
            _ => continue,
        };
        emit(tag, start, i);
    }
}
pub fn highlight(buf: &gtk::TextBuffer) {
    let (a, b) = buf.bounds();
    // Seules nos catégories : l’erreur, la recherche et les étiquettes de
    // GtkSourceView restent en place.
    for tag in TAGS {
        buf.remove_tag_by_name(tag, &a, &b);
    }
    let mut offset = 0;
    for line in buf.text(&a, &b, false).split('\n') {
        tokens(line, |tag, start, end| {
            buf.apply_tag_by_name(
                tag,
                &buf.iter_at_offset(offset + start as i32),
                &buf.iter_at_offset(offset + end as i32),
            )
        });
        offset += line.chars().count() as i32 + 1;
    }
}
