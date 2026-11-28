//! Developer and CI commands (ARCH 15). Run `cargo xtask help`.
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

mod boundaries;
mod brand;
mod errors;
mod new_module;
mod pack;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

/// First argument that is neither a flag nor a flag's value.
fn positional<'a>(args: &'a [String], value_flags: &[&str]) -> Option<&'a String> {
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
        } else if value_flags.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with("--") {
            return Some(a);
        }
    }
    None
}

/// Absolute form of `p` with every existing ancestor resolved (so `..` and links are followed).
fn resolve(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    let mut rest = Vec::new();
    let mut cur = abs.as_path();
    loop {
        if let Ok(c) = std::fs::canonicalize(cur) {
            return rest
                .iter()
                .rev()
                .fold(c, |acc: PathBuf, part| acc.join(part));
        }
        match (cur.parent(), cur.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                cur = parent;
            }
            _ => return abs,
        }
    }
}

/// Is `p` the repository `root` or inside it?
pub fn inside(root: &Path, p: &Path) -> bool {
    resolve(p).starts_with(resolve(root))
}

const HELP: &str = "cargo xtask <command>

  new-module <id> [--name N] [--description D] [--force]
                       scaffold modules/<id> from templates/module
  boundaries           check crate dependency rules (cargo metadata) and that modules are Rust only
  pack [id] [--release] [--out DIR] [--release-catalog]
                       build one or every module pack and index.json into target/packs
                       (--release-catalog leaves out internal modules; PF_SIGNING_KEY also signs)
  keygen --out PATH [--force]
                       new Ed25519 key pair: secret to PATH (outside the repo), public printed
  sign --index PATH [--key-file F]
                       write PATH.sig with PF_SIGNING_KEY or the key in F
  errors check         error code rules (ARCH 17.1)
  errors docs          write docs/ERRORS.md
  brand-check          deny-list scan of files, history, packs and bundles
                       (PF_BRAND_DENYLIST or PF_BRAND_DENYLIST_FILE; fails closed without one)
  dev [--port N]       build debug packs, then run pf-host on 127.0.0.1:N (default 8484)
  help                 this text
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    let rest = &args[args.len().min(1)..];
    let result = match cmd {
        "new-module" => cmd_new_module(rest),
        "boundaries" => boundaries::run(&root()),
        "pack" => cmd_pack(rest),
        "keygen" => cmd_keygen(rest),
        "sign" => cmd_sign(rest),
        "errors" => errors::run(&root(), rest),
        "brand-check" => brand::run(&root()),
        "dev" => return cmd_dev(rest),
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command {other:?}\n\n{HELP}")),
    };
    report(result)
}

fn report(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_new_module(args: &[String]) -> Result<(), String> {
    let id = args.first().ok_or("usage: cargo xtask new-module <id>")?;
    let n = new_module::names(
        id,
        flag(args, "--name").as_deref(),
        flag(args, "--description").as_deref(),
    )?;
    let force = args.iter().any(|a| a == "--force");
    let dest = root().join("modules").join(id);
    let written = new_module::scaffold(&root().join("templates/module"), &dest, &n, force)?;
    println!("created {} files in modules/{id}", written.len());
    println!("next: cargo test -p pf-mod-{id}, then read docs/MODULES-GUIDE.md");
    Ok(())
}

fn cmd_pack(args: &[String]) -> Result<(), String> {
    let out = flag(args, "--out")
        .map(PathBuf::from)
        .unwrap_or_else(|| root().join("target/packs"));
    let opts = pack::PackOpts {
        id: positional(args, &["--out"]).cloned(),
        release: has(args, "--release"),
        out,
        release_catalog: has(args, "--release-catalog"),
    };
    pack::run_pack(&root(), &opts)
}

fn cmd_keygen(args: &[String]) -> Result<(), String> {
    let out = flag(args, "--out")
        .ok_or("usage: cargo xtask keygen --out PATH (outside the repository)")?;
    pack::run_keygen(&root(), Path::new(&out), has(args, "--force"))
}

fn cmd_sign(args: &[String]) -> Result<(), String> {
    let index =
        flag(args, "--index").ok_or("usage: cargo xtask sign --index PATH [--key-file F]")?;
    let key_file = flag(args, "--key-file").map(PathBuf::from);
    pack::run_sign(Path::new(&index), key_file.as_deref())
}

fn cmd_dev(args: &[String]) -> ExitCode {
    let port = match flag(args, "--port").map(|p| p.parse::<u16>()) {
        None => 8484,
        Some(Ok(p)) => p,
        Some(Err(e)) => return report(Err(format!("--port: {e}"))),
    };
    match pack::run_dev(&root(), port) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(e) => report(Err(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn positional_skips_flag_values() {
        assert_eq!(
            positional(&s(&["--out", "d", "demo", "--release"]), &["--out"]).map(String::as_str),
            Some("demo")
        );
        assert_eq!(
            positional(&s(&["--release", "--out", "d"]), &["--out"]),
            None
        );
    }

    #[test]
    fn inside_resolves_dots_and_missing_paths() {
        let r = root();
        assert!(inside(&r, &r.join("a/b/c.key")));
        assert!(inside(&r, &r.join("xtask/../x.key")));
        let dir = tempfile::tempdir().unwrap();
        assert!(!inside(&r, &dir.path().join("x.key")));
    }
}
