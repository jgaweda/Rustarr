//! `cargo xtask new-module <id>`: scaffold `modules/<id>` from `templates/module/`.
//! Nothing in the host or the shell is edited (03-MODULES.md, "Adding a module later").
use std::path::{Path, PathBuf};

/// The names a module id expands to inside the template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    /// `arr-core`: crate suffix, topic prefix, URL segment.
    pub id: String,
    /// `arr_core`: Rust lib name and table prefix.
    pub snake: String,
    /// `ARR_CORE`: Rust constant prefix.
    pub konst: String,
    /// `ARRCORE`: error code owner (letters and digits only).
    pub code: String,
    /// `ArrCore`: struct prefix.
    pub pascal: String,
    pub name: String,
    pub description: String,
}

pub fn validate_id(id: &str) -> Result<(), String> {
    let ok = id.len() >= 2
        && id.len() <= 32
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "invalid module id {id:?}: use 2 to 32 of a-z, 0-9 and single dashes, starting with a letter"
        ))
    }
}

pub fn names(id: &str, name: Option<&str>, description: Option<&str>) -> Result<Names, String> {
    validate_id(id)?;
    let pascal: String = id
        .split('-')
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect();
    let human = name.map(str::to_owned).unwrap_or_else(|| {
        id.split('-')
            .map(|p| {
                let mut c = p.chars();
                c.next()
                    .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    });
    Ok(Names {
        id: id.to_owned(),
        snake: id.replace('-', "_"),
        konst: id.replace('-', "_").to_ascii_uppercase(),
        code: id.replace('-', "").to_ascii_uppercase(),
        pascal,
        description: description
            .map(str::to_owned)
            .unwrap_or_else(|| format!("{human} module.")),
        name: human,
    })
}

pub fn render(text: &str, n: &Names) -> String {
    text.replace("{{id}}", &n.id)
        .replace("{{snake}}", &n.snake)
        .replace("{{CONST}}", &n.konst)
        .replace("{{CODE}}", &n.code)
        .replace("{{Struct}}", &n.pascal)
        .replace("{{name}}", &n.name)
        .replace("{{description}}", &n.description)
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name == "node_modules" || name == "dist" {
            continue;
        }
        if p.is_dir() {
            files(&p, out)?
        } else {
            out.push(p)
        }
    }
    Ok(())
}

/// Copy and render the template into `dest`. Refuses to overwrite unless `force`.
pub fn scaffold(
    template: &Path,
    dest: &Path,
    n: &Names,
    force: bool,
) -> Result<Vec<PathBuf>, String> {
    if dest.exists() && !force {
        return Err(format!(
            "{} already exists (use --force to overwrite template files)",
            dest.display()
        ));
    }
    let mut list = Vec::new();
    files(template, &mut list).map_err(|e| format!("read template: {e}"))?;
    let mut written = Vec::new();
    for src in list {
        let rel = src.strip_prefix(template).map_err(|e| e.to_string())?;
        let rel_s = render(&rel.to_string_lossy(), n);
        let target = dest.join(rel_s);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
        }
        let bytes = std::fs::read(&src).map_err(|e| format!("read {}: {e}", src.display()))?;
        match String::from_utf8(bytes) {
            Ok(text) => {
                let out = render(&text, n);
                if out.contains("{{") && !rel.to_string_lossy().ends_with(".svelte") {
                    return Err(format!("unrendered placeholder left in {}", rel.display()));
                }
                std::fs::write(&target, out)
                    .map_err(|e| format!("write {}: {e}", target.display()))?;
            }
            Err(e) => std::fs::write(&target, e.into_bytes())
                .map_err(|e| format!("write {}: {e}", target.display()))?,
        }
        written.push(target);
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_expand_from_a_dashed_id() {
        let n = names("arr-core", None, None).unwrap();
        assert_eq!(n.snake, "arr_core");
        assert_eq!(n.konst, "ARR_CORE");
        assert_eq!(n.code, "ARRCORE");
        assert_eq!(n.pascal, "ArrCore");
        assert_eq!(n.name, "Arr Core");
    }

    #[test]
    fn bad_ids_are_refused() {
        for id in ["", "a", "Demo", "1abc", "a_b", "a-", "a--b", "a b"] {
            assert!(validate_id(id).is_err(), "{id}");
        }
        assert!(validate_id("dl-sabnzbd").is_ok());
    }

    #[test]
    fn scaffold_renders_every_placeholder() {
        let template = Path::new(env!("CARGO_MANIFEST_DIR")).join("../templates/module");
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("x");
        let n = names("my-thing", None, None).unwrap();
        let written = scaffold(&template, &dest, &n, false).unwrap();
        assert!(written.iter().any(|p| p.ends_with("module.json")));
        let m: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dest.join("module.json")).unwrap())
                .unwrap();
        assert_eq!(m["id"], "my-thing");
        let codes = std::fs::read_to_string(dest.join("src/codes.rs")).unwrap();
        assert!(codes.contains("MY_THING_DB_RECORD") && codes.contains("\"MYTHING-DB-001\""));
        assert!(
            scaffold(&template, &dest, &n, false).is_err(),
            "must not overwrite"
        );
    }
}
