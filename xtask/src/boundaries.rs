//! `cargo xtask boundaries`: the dependency rules of ARCH 2 (as amended by DECISIONS L1 and L2:
//! wire types live in `pf-core`, transport in `pf-ipc`) and the language rule of ARCH 19.4.
use std::path::{Path, PathBuf};

use serde_json::Value;

/// Platform crates with a fixed rule. Any other workspace member that is not a module and not
/// `xtask` is a pure helper crate (external crates only).
const PLATFORM: &[&str] = &[
    "pf-core",
    "pf-ipc",
    "pf-sdk",
    "pf-pack",
    "pf-http",
    "pf-testkit",
    "pf-host",
    "pf-dev",
];

fn is_module(name: &str) -> bool {
    name.starts_with("pf-mod-")
}

/// Workspace crates `name` may use as normal or build dependencies. `None` means anything.
fn allowed(name: &str, helpers: &[String]) -> Option<Vec<String>> {
    let v = |xs: &[&str]| Some(xs.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    match name {
        "xtask" => None,
        "pf-core" | "pf-http" => v(&[]),
        "pf-ipc" | "pf-pack" => v(&["pf-core"]),
        "pf-sdk" => v(&["pf-core", "pf-ipc"]),
        "pf-testkit" => v(&["pf-sdk", "pf-core", "pf-ipc"]),
        "pf-host" => v(&["pf-core", "pf-ipc", "pf-pack", "pf-http"]),
        "pf-dev" => v(&["pf-host", "pf-pack", "pf-core", "pf-ipc"]),
        m if is_module(m) => {
            let mut a: Vec<String> = vec!["pf-sdk".into(), "pf-http".into()];
            a.extend(helpers.iter().cloned());
            Some(a)
        }
        _ => v(&[]),
    }
}

/// Dependencies that are refused for every kind, dev included.
fn never(from: &str, to: &str) -> Option<&'static str> {
    if from == "xtask" {
        return None;
    }
    if is_module(to) {
        return Some(
            "nothing but xtask may depend on a module (the host knows no module at compile time)",
        );
    }
    if is_module(from) && to == "pf-host" {
        return Some("a module never depends on pf-host");
    }
    if from == "pf-host" && to == "pf-sdk" {
        return Some("pf-host never depends on pf-sdk (use pf-core and pf-ipc)");
    }
    None
}

/// Check a parsed `cargo metadata --format-version 1` document. Returns one line per violation.
pub fn check_metadata(meta: &Value) -> Result<Vec<String>, String> {
    let members: Vec<&str> = meta["workspace_members"]
        .as_array()
        .ok_or("metadata has no workspace_members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let packages: Vec<&Value> = meta["packages"]
        .as_array()
        .ok_or("metadata has no packages")?
        .iter()
        .filter(|p| p["id"].as_str().is_some_and(|id| members.contains(&id)))
        .collect();
    let names: Vec<String> = packages
        .iter()
        .filter_map(|p| p["name"].as_str().map(str::to_owned))
        .collect();
    let helpers: Vec<String> = names
        .iter()
        .filter(|n| !is_module(n) && *n != "xtask" && !PLATFORM.contains(&n.as_str()))
        .cloned()
        .collect();
    let mut out = Vec::new();
    for p in &packages {
        let from = p["name"].as_str().unwrap_or("?");
        let rule = allowed(from, &helpers);
        for d in p["dependencies"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            let to = d["name"].as_str().unwrap_or("?");
            if !names.iter().any(|n| n == to) {
                continue; // external crate
            }
            let kind = d["kind"].as_str().unwrap_or("normal");
            if let Some(why) = never(from, to) {
                out.push(format!("{from} -> {to} ({kind}): {why}"));
                continue;
            }
            let Some(ok) = &rule else { continue };
            let permitted = match kind {
                "dev" => {
                    // Dev dependencies of platform crates are only held to the hard rules above;
                    // modules get exactly their normal set plus pf-testkit.
                    !is_module(from) || to == "pf-testkit" || ok.iter().any(|a| a == to)
                }
                _ => ok.iter().any(|a| a == to),
            };
            if !permitted {
                let list = if ok.is_empty() {
                    "external crates only".to_owned()
                } else {
                    ok.join(", ")
                };
                out.push(format!(
                    "{from} -> {to} ({kind}): {from} may depend on {list}"
                ));
            }
        }
    }
    Ok(out)
}

const FOREIGN_EXT: &[&str] = &["py", "sh", "js", "ps1", "rb"];

/// Is this file another language (ARCH 19.4)? `head` is the first bytes of the file.
pub fn foreign_file(path: &Path, head: &[u8]) -> Option<&'static str> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if let Some(e) = ext
        && FOREIGN_EXT.contains(&e.as_str())
    {
        return Some("script extension");
    }
    // `#![...]` is a Rust inner attribute, not an interpreter line.
    if head.starts_with(b"#!") && head.get(2) != Some(&b'[') {
        return Some("interpreter line");
    }
    None
}

/// Scan one module directory (skipping `web/`, `target/` and `node_modules/`).
pub fn scan_module_dir(dir: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("read {}: {e}", dir.display()))?;
    for e in rd {
        let e = e.map_err(|e| e.to_string())?;
        let p = e.path();
        let ft = e.file_type().map_err(|e| e.to_string())?;
        let name = e.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            if dir == base && (name == "web" || name == "target") || name == "node_modules" {
                continue;
            }
            walk(base, &p, out)?;
        } else if ft.is_file() {
            let mut head = [0u8; 3];
            let n = std::fs::File::open(&p)
                .and_then(|mut f| std::io::Read::read(&mut f, &mut head))
                .map_err(|e| format!("read {}: {e}", p.display()))?;
            if let Some(why) = foreign_file(&p, &head[..n]) {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .display()
                    .to_string()
                    .replace('\\', "/");
                out.push(format!("{rel}: {why} (ARCH 19: every module is Rust)"));
            }
        }
    }
    Ok(())
}

pub fn module_dirs(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join("modules");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.join("module.json").is_file())
        .collect();
    v.sort();
    Ok(v)
}

pub fn run(root: &Path) -> Result<(), String> {
    let out = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("run cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let meta: Value =
        serde_json::from_slice(&out.stdout).map_err(|e| format!("parse cargo metadata: {e}"))?;
    let mut problems = check_metadata(&meta)?;
    let dirs = module_dirs(root)?;
    for d in &dirs {
        let id = d
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        problems.extend(
            scan_module_dir(d)?
                .into_iter()
                .map(|p| format!("modules/{id}/{p}")),
        );
    }
    if problems.is_empty() {
        let n = meta["workspace_members"].as_array().map_or(0, Vec::len);
        println!(
            "boundaries: ok ({n} workspace crates, {} module directories)",
            dirs.len()
        );
        Ok(())
    } else {
        for p in &problems {
            println!("  {p}");
        }
        Err(format!("boundaries: {} violation(s)", problems.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    type Deps = &'static [(&'static str, Option<&'static str>)];
    type Crate = (&'static str, Deps);

    fn doc(crates: &[Crate]) -> Value {
        let mut pkgs: Vec<Value> = crates
            .iter()
            .map(|(name, deps)| {
                json!({
                    "id": format!("path+file:///ws/{name}#0.1.0"),
                    "name": name,
                    "dependencies": deps.iter().map(|(d, k)| json!({ "name": d, "kind": k })).collect::<Vec<_>>(),
                })
            })
            .collect();
        let members: Vec<Value> = pkgs.iter().map(|p| p["id"].clone()).collect();
        pkgs.push(json!({ "id": "registry+serde#1.0", "name": "serde", "dependencies": [] }));
        json!({ "workspace_members": members, "packages": pkgs })
    }

    fn clean() -> Vec<Crate> {
        vec![
            ("pf-core", &[("serde", None)]),
            ("pf-ipc", &[("pf-core", None)]),
            ("pf-sdk", &[("pf-core", None), ("pf-ipc", None)]),
            ("pf-pack", &[("pf-core", None)]),
            ("pf-http", &[]),
            ("pf-testkit", &[("pf-sdk", None)]),
            (
                "pf-host",
                &[
                    ("pf-core", None),
                    ("pf-ipc", None),
                    ("pf-pack", None),
                    ("pf-http", None),
                ],
            ),
            ("pf-dev", &[("pf-host", None), ("pf-pack", None)]),
            ("pf-procfs", &[("serde", None)]),
            (
                "pf-mod-demo",
                &[
                    ("pf-sdk", None),
                    ("pf-procfs", None),
                    ("pf-testkit", Some("dev")),
                ],
            ),
            (
                "pf-mod-other",
                &[("pf-sdk", None), ("pf-http", Some("build"))],
            ),
            ("xtask", &[("pf-pack", None), ("pf-mod-demo", None)]),
        ]
    }

    fn with(extra: Crate) -> Vec<String> {
        let mut c = clean();
        c.retain(|(n, _)| *n != extra.0);
        c.push(extra);
        check_metadata(&doc(&c)).unwrap()
    }

    #[test]
    fn clean_doc_passes() {
        assert_eq!(
            check_metadata(&doc(&clean())).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn module_depending_on_module_fails() {
        let v = with(("pf-mod-other", &[("pf-sdk", None), ("pf-mod-demo", None)]));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].starts_with("pf-mod-other -> pf-mod-demo"));
        // Even as a dev dependency.
        assert_eq!(
            with(("pf-mod-other", &[("pf-mod-demo", Some("dev"))])).len(),
            1
        );
    }

    #[test]
    fn host_depending_on_module_fails() {
        let v = with(("pf-host", &[("pf-core", None), ("pf-mod-demo", None)]));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].starts_with("pf-host -> pf-mod-demo"));
    }

    #[test]
    fn host_depending_on_sdk_fails() {
        let v = with(("pf-host", &[("pf-sdk", None)]));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].contains("never depends on pf-sdk"));
        assert_eq!(with(("pf-host", &[("pf-sdk", Some("dev"))])).len(), 1);
    }

    #[test]
    fn module_depending_on_host_or_testkit_at_runtime_fails() {
        assert_eq!(with(("pf-mod-demo", &[("pf-host", Some("dev"))])).len(), 1);
        assert_eq!(with(("pf-mod-demo", &[("pf-testkit", None)])).len(), 1);
        assert_eq!(with(("pf-mod-demo", &[("pf-core", None)])).len(), 1);
    }

    #[test]
    fn layer_rules_hold() {
        assert_eq!(with(("pf-core", &[("pf-ipc", None)])).len(), 1);
        assert_eq!(with(("pf-pack", &[("pf-sdk", None)])).len(), 1);
        assert_eq!(with(("pf-http", &[("pf-core", Some("build"))])).len(), 1);
        assert_eq!(with(("pf-procfs", &[("pf-core", None)])).len(), 1);
        assert_eq!(with(("pf-dev", &[("pf-sdk", None)])).len(), 1);
        // Platform dev dependencies are held only to the hard rules.
        assert!(with(("pf-sdk", &[("pf-core", None), ("pf-testkit", Some("dev"))])).is_empty());
    }

    #[test]
    fn foreign_files_are_found() {
        assert!(foreign_file(Path::new("a/run.sh"), b"").is_some());
        assert!(foreign_file(Path::new("a/x.PY"), b"").is_some());
        assert!(foreign_file(Path::new("tool"), b"#!/usr/bin/env bash").is_some());
        assert!(foreign_file(Path::new("src/lib.rs"), b"#![forbid(unsafe_code)]").is_none());
        assert!(foreign_file(Path::new("src/main.rs"), b"use x;").is_none());
    }

    #[test]
    fn module_dir_scan_skips_web_and_target() {
        let dir = tempfile::tempdir().unwrap();
        let m = dir.path();
        std::fs::create_dir_all(m.join("src")).unwrap();
        std::fs::create_dir_all(m.join("web/dist")).unwrap();
        std::fs::create_dir_all(m.join("target")).unwrap();
        std::fs::write(m.join("src/lib.rs"), "#![allow(x)]").unwrap();
        std::fs::write(m.join("web/dist/entry.js"), "x").unwrap();
        std::fs::write(m.join("target/build.sh"), "x").unwrap();
        assert!(scan_module_dir(m).unwrap().is_empty());
        std::fs::write(m.join("src/helper.py"), "print(1)").unwrap();
        std::fs::write(m.join("src/tool"), "#!/bin/sh\n").unwrap();
        let v = scan_module_dir(m).unwrap();
        assert_eq!(v.len(), 2, "{v:?}");
    }
}
