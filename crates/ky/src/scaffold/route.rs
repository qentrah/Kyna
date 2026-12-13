use super::{option, root, Result};
use std::{collections::BTreeSet, fs, io::Write};

pub(super) fn generate(mut args: Vec<String>, quiet: bool) -> Result<()> {
    let method = option(&mut args, "--method")?
        .unwrap_or_else(|| "get".into())
        .to_ascii_lowercase();
    let url = option(&mut args, "--path")?;
    let [_, name] = args.as_slice() else {
        return Err("expected route NAME".into());
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("invalid route name".into());
    }
    if !matches!(
        method.as_str(),
        "get" | "put" | "post" | "delete" | "patch" | "head" | "options"
    ) {
        return Err("unknown HTTP method".into());
    }
    let url = url.unwrap_or_else(|| format!("/{name}"));
    let mut params = BTreeSet::new();
    let segments = url.strip_prefix('/').ok_or("path must begin with '/'")?;
    if !segments.is_empty() {
        for part in segments.split('/') {
            if let Some(p) = part.strip_prefix(':') {
                if p.is_empty()
                    || p.as_bytes()[0].is_ascii_digit()
                    || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err("invalid path parameter".into());
                }
                if !params.insert(p) {
                    return Err(format!("duplicate parameter :{p}"));
                }
            } else if part.is_empty()
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
            {
                return Err("invalid route path".into());
            }
        }
    }
    let routes = root()?.join("src/routes");
    let index = routes.join("index.kyna");
    let text = fs::read_to_string(&index).map_err(|e| format!("{}: {e}", index.display()))?;
    let mut alias = name.to_ascii_lowercase().replace('-', "_");
    if alias.as_bytes()[0].is_ascii_digit() {
        alias.insert(0, '_');
    }
    alias.push_str("Route");
    if text.contains(&format!("app.{method}(\"{url}\"")) {
        return Err(format!("{method} {url} is already registered"));
    }
    if text.contains(&format!(" as {alias};")) {
        return Err(format!("alias {alias} is already registered"));
    }
    let mut import = Some(format!("import \"./{name}.kyna\" as {alias};"));
    let mut route = Some(format!("    app.{method}(\"{url}\", {alias}.index);"));
    let mut updated = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        updated.push_str(line);
        let insertion = match line.trim_end_matches(['\r', '\n']) {
            "# ky:imports" => import.take(),
            "    # ky:routes" => route.take(),
            _ => None,
        };
        if let Some(insertion) = insertion {
            let newline = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
            if !line.ends_with('\n') {
                updated.push_str(newline);
            }
            updated.push_str(&insertion);
            updated.push_str(newline);
        }
    }
    if import.is_some() || route.is_some() {
        return Err("routes/index.kyna is missing its generation markers".into());
    }
    let path = routes.join(format!("{name}.kyna"));
    let mut file = fs::File::create_new(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let source = format!(
        r#"# ky:route method={method} path="{url}" handler=index
include http;

export fn index(request: object): object {{
    return http.json({{
        route: "{name}",
        method: request.method,
        path: request.path,
        params: request.params,
        query: request.query
    }});
}}
"#
    );
    let write = file
        .write_all(source.as_bytes())
        .and_then(|_| crate::project::replace(&index, updated.as_bytes()));
    if let Err(error) = write {
        let _ = fs::remove_file(path);
        return Err(error.to_string());
    }
    if !quiet {
        println!(
            "Generated {method} {url}\n  Route  {}\n  Wired  src/routes/index.kyna",
            path.display()
        );
    }
    Ok(())
}
