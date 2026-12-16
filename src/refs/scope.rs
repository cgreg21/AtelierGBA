use super::*;
pub fn scoped(
    p: &Value,
    nodes: &Value,
    owner: &str,
    src: &str,
    ids: &std::collections::HashMap<String, String>,
) -> Result<String, String> {
    let mut out = String::new();
    for (i, line) in src.split_inclusive('\n').enumerate() {
        let mut next = tokens(&node_paths(line), |path| {
            let n = resolve(nodes, owner, path)
                .ok_or_else(|| format!("ligne {} · Référence introuvable : ${path}", i + 1))?;
            Ok(ids[n].clone())
        })?;
        let code = line.split('#').next().unwrap().trim();
        if let Some((source, signal)) = code
            .strip_prefix("func ")
            .unwrap_or(code)
            .trim_end_matches(':')
            .strip_suffix(')')
            .and_then(|s| s.split_once('(').map(|a| a.0))
            .and_then(|f| callback(p, nodes, f))
        {
            next = next.replacen(
                &format!("_on_{source}_{signal}"),
                &format!("_on_{}_{signal}", ids[&source]),
                1,
            );
        }
        out.push_str(&next);
    }
    Ok(out)
}
