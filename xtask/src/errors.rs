//! `cargo xtask errors check|docs`: the error code rules of ARCH 17.1.
//!
//! The scan is a small Rust lexer, not a parser: comments, doc comments and `#[cfg(test)]`
//! items are dropped, then `define_errors! { NAME = ("CODE", "title", "help", Sev, 500); }`
//! declarations and `pf_err!(path::NAME, ...)` uses are read from the token stream.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(String),
    Punct(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decl {
    pub name: String,
    pub code: String,
    pub title: String,
    pub help: String,
    pub severity: String,
    pub status: String,
    pub krate: String,
    pub file: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub name: String,
    pub file: String,
    pub line: usize,
}

fn lex(src: &str) -> Vec<(Tok, usize)> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1usize);
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' {
            line += 1;
            i += 1;
        } else if ch.is_whitespace() {
            i += 1;
        } else if ch == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if ch == '/' && at(i + 1) == '*' {
            let mut depth = 0usize;
            while i < c.len() {
                if c[i] == '/' && at(i + 1) == '*' {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && at(i + 1) == '/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
            }
        } else if ch == '"' || ((ch == 'b' || ch == 'c') && at(i + 1) == '"') {
            let start = line;
            i += if ch == '"' { 1 } else { 2 };
            let mut s = String::new();
            while i < c.len() && c[i] != '"' {
                if c[i] == '\\' {
                    let e = at(i + 1);
                    i += 2;
                    match e {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        '\n' => {
                            line += 1;
                            while i < c.len() && c[i].is_whitespace() {
                                if c[i] == '\n' {
                                    line += 1;
                                }
                                i += 1;
                            }
                        }
                        other => s.push(other),
                    }
                } else {
                    if c[i] == '\n' {
                        line += 1;
                    }
                    s.push(c[i]);
                    i += 1;
                }
            }
            i += 1;
            out.push((Tok::Str(s), start));
        } else if (ch == 'r' && (at(i + 1) == '"' || at(i + 1) == '#'))
            || (ch == 'b' && at(i + 1) == 'r' && (at(i + 2) == '"' || at(i + 2) == '#'))
        {
            let start = line;
            let mut j = i + if ch == 'r' { 1 } else { 2 };
            let mut hashes = 0;
            while at(j) == '#' {
                hashes += 1;
                j += 1;
            }
            if at(j) != '"' {
                // `r#ident` raw identifier.
                let mut s = String::new();
                while at(j).is_alphanumeric() || at(j) == '_' {
                    s.push(c[j]);
                    j += 1;
                }
                out.push((Tok::Ident(s), line));
                i = j;
                continue;
            }
            j += 1;
            let mut s = String::new();
            loop {
                if j >= c.len() {
                    break;
                }
                if c[j] == '"' && (0..hashes).all(|k| at(j + 1 + k) == '#') {
                    j += 1 + hashes;
                    break;
                }
                if c[j] == '\n' {
                    line += 1;
                }
                s.push(c[j]);
                j += 1;
            }
            i = j;
            out.push((Tok::Str(s), start));
        } else if ch == '\'' {
            // Char literal or lifetime.
            if at(i + 1) == '\\' {
                i += 2;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if at(i + 2) == '\'' {
                i += 3;
            } else {
                out.push((Tok::Punct('\''), line));
                i += 1;
            }
        } else if ch.is_alphabetic() || ch == '_' {
            let mut s = String::new();
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                s.push(c[i]);
                i += 1;
            }
            out.push((Tok::Ident(s), line));
        } else if ch.is_ascii_digit() {
            let mut s = String::new();
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                s.push(c[i]);
                i += 1;
            }
            out.push((Tok::Num(s), line));
        } else {
            out.push((Tok::Punct(ch), line));
            i += 1;
        }
    }
    out
}

fn is_punct(t: Option<&(Tok, usize)>, p: char) -> bool {
    matches!(t, Some((Tok::Punct(x), _)) if *x == p)
}

fn ident(t: Option<&(Tok, usize)>) -> Option<&str> {
    match t {
        Some((Tok::Ident(s), _)) => Some(s),
        _ => None,
    }
}

/// Drop every item annotated `#[cfg(test)]` (a block or a `;`-terminated item).
fn strip_test_items(toks: Vec<(Tok, usize)>) -> Vec<(Tok, usize)> {
    let mut out = Vec::with_capacity(toks.len());
    let mut i = 0;
    while i < toks.len() {
        let is_cfg_test = is_punct(toks.get(i), '#')
            && is_punct(toks.get(i + 1), '[')
            && ident(toks.get(i + 2)) == Some("cfg")
            && is_punct(toks.get(i + 3), '(')
            && ident(toks.get(i + 4)) == Some("test")
            && is_punct(toks.get(i + 5), ')')
            && is_punct(toks.get(i + 6), ']');
        if !is_cfg_test {
            out.push(toks[i].clone());
            i += 1;
            continue;
        }
        i += 7;
        while i < toks.len() && !is_punct(toks.get(i), '{') && !is_punct(toks.get(i), ';') {
            i += 1;
        }
        if is_punct(toks.get(i), '{') {
            let mut depth = 0usize;
            while i < toks.len() {
                if is_punct(toks.get(i), '{') {
                    depth += 1;
                } else if is_punct(toks.get(i), '}') {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                i += 1;
            }
        }
        i += 1;
    }
    out
}

fn is_const_name(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase())
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Read declarations and uses from one source file.
pub fn scan_source(krate: &str, file: &str, src: &str) -> (Vec<Decl>, Vec<Use>) {
    let t = strip_test_items(lex(src));
    let mut decls = Vec::new();
    let mut uses = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let name = ident(t.get(i));
        if !is_punct(t.get(i + 1), '!') || (name != Some("define_errors") && name != Some("pf_err"))
        {
            i += 1;
            continue;
        }
        if name == Some("pf_err") {
            if is_punct(t.get(i + 2), '(') {
                let mut j = i + 3;
                let mut last = None;
                while let Some(id) = ident(t.get(j)) {
                    last = Some((id.to_owned(), t[j].1));
                    if is_punct(t.get(j + 1), ':') && is_punct(t.get(j + 2), ':') {
                        j += 3;
                    } else {
                        break;
                    }
                }
                if let Some((n, line)) = last
                    && is_const_name(&n)
                {
                    uses.push(Use {
                        name: n,
                        file: file.to_owned(),
                        line,
                    });
                }
            }
            i += 2;
            continue;
        }
        // define_errors! { ... }
        let mut j = i + 2;
        if !is_punct(t.get(j), '{') && !is_punct(t.get(j), '(') {
            i += 1;
            continue;
        }
        j += 1;
        loop {
            let entry = (|| {
                let n = ident(t.get(j))?;
                let line = t[j].1;
                let mut k = j + 1;
                let take_punct = |p: char, k: &mut usize| -> Option<()> {
                    if is_punct(t.get(*k), p) {
                        *k += 1;
                        Some(())
                    } else {
                        None
                    }
                };
                take_punct('=', &mut k)?;
                take_punct('(', &mut k)?;
                let mut strs = Vec::new();
                for _ in 0..3 {
                    match t.get(k) {
                        Some((Tok::Str(s), _)) => strs.push(s.clone()),
                        _ => return None,
                    }
                    k += 1;
                    take_punct(',', &mut k)?;
                }
                let sev = ident(t.get(k))?.to_owned();
                k += 1;
                take_punct(',', &mut k)?;
                let status = match t.get(k) {
                    Some((Tok::Num(s), _)) => s.clone(),
                    _ => return None,
                };
                k += 1;
                take_punct(')', &mut k)?;
                take_punct(';', &mut k)?;
                Some((
                    Decl {
                        name: n.to_owned(),
                        code: strs[0].clone(),
                        title: strs[1].clone(),
                        help: strs[2].clone(),
                        severity: sev,
                        status,
                        krate: krate.to_owned(),
                        file: file.to_owned(),
                        line,
                    },
                    k,
                ))
            })();
            match entry {
                Some((d, k)) => {
                    decls.push(d);
                    j = k;
                }
                None => break,
            }
        }
        i = j.max(i + 1);
    }
    (decls, uses)
}

/// `OWNER-AREA-NNN`: OWNER `[A-Z0-9]+`, AREA `[A-Z]+`, NNN three digits.
pub fn well_formed(code: &str) -> bool {
    let p: Vec<&str> = code.split('-').collect();
    p.len() == 3
        && !p[0].is_empty()
        && p[0]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && !p[1].is_empty()
        && p[1].chars().all(|c| c.is_ascii_uppercase())
        && p[2].len() == 3
        && p[2].chars().all(|c| c.is_ascii_digit())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    /// Names raised from more than one site.
    pub shared: Vec<String>,
}

pub fn check(decls: &[Decl], uses: &[Use]) -> Report {
    let mut r = Report::default();
    let mut by_code: BTreeMap<&str, Vec<&Decl>> = BTreeMap::new();
    let mut by_name: BTreeMap<&str, Vec<&Decl>> = BTreeMap::new();
    for d in decls {
        if !well_formed(&d.code) {
            r.errors.push(format!(
                "{}:{}: {} has malformed code {:?} (want OWNER-AREA-NNN)",
                d.file, d.line, d.name, d.code
            ));
        }
        by_code.entry(&d.code).or_default().push(d);
        by_name.entry(&d.name).or_default().push(d);
    }
    for (code, ds) in &by_code {
        if ds.len() > 1 {
            let at: Vec<String> = ds
                .iter()
                .map(|d| format!("{} ({}:{})", d.name, d.file, d.line))
                .collect();
            r.errors.push(format!(
                "code {code} is declared {} times: {}",
                ds.len(),
                at.join(", ")
            ));
        }
    }
    for (name, ds) in &by_name {
        if ds.len() > 1 {
            let at: Vec<String> = ds
                .iter()
                .map(|d| format!("{}:{}", d.file, d.line))
                .collect();
            r.errors.push(format!(
                "name {name} is declared {} times: {}",
                ds.len(),
                at.join(", ")
            ));
        }
    }
    let mut used: BTreeMap<&str, Vec<&Use>> = BTreeMap::new();
    for u in uses {
        used.entry(&u.name).or_default().push(u);
    }
    for d in decls {
        if !used.contains_key(d.name.as_str()) {
            r.errors.push(format!(
                "{}:{}: {} ({}) is declared but never raised with pf_err!",
                d.file, d.line, d.name, d.code
            ));
        }
    }
    for (name, us) in &used {
        if !by_name.contains_key(name) {
            for u in us {
                r.errors.push(format!(
                    "{}:{}: pf_err!({name}) names no declared code",
                    u.file, u.line
                ));
            }
        } else if us.len() > 1 {
            let at: Vec<String> = us
                .iter()
                .map(|u| format!("{}:{}", u.file, u.line))
                .collect();
            r.warnings.push(format!(
                "{name} is raised from {} sites (ARCH 17.1 wants one): {}",
                us.len(),
                at.join(", ")
            ));
            r.shared.push((*name).to_owned());
        }
    }
    r
}

fn md(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

pub fn render_docs(decls: &[Decl]) -> String {
    let mut ds: Vec<&Decl> = decls.iter().collect();
    ds.sort_by(|a, b| a.code.cmp(&b.code));
    let mut s = String::from(
        "# Error codes\n\nGenerated by `cargo xtask errors docs` from every `define_errors!` in the workspace \
         (ARCH 17.1). Do not edit by hand.\n\n\
         | Code | Title | Help | Severity | HTTP | Crate | File |\n\
         | ---- | ----- | ---- | -------- | ---- | ----- | ---- |\n",
    );
    for d in ds {
        s.push_str(&format!(
            "| `{}` | {} | {} | {} | {} | `{}` | `{}` |\n",
            d.code,
            md(&d.title),
            md(&d.help),
            d.severity,
            d.status,
            d.krate,
            d.file
        ));
    }
    s
}

// ---------- workspace IO ----------

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return Ok(()),
    };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            // Integration tests, benches and examples are not failure sites.
            if !matches!(
                name.as_str(),
                "target" | "node_modules" | "web" | "tests" | "benches" | "examples"
            ) {
                rs_files(&p, out)?;
            }
        } else if name.ends_with(".rs") {
            out.push(p);
        }
    }
    Ok(())
}

/// Package name from the nearest Cargo.toml above `file`.
fn crate_of(root: &Path, file: &Path) -> String {
    let mut dir = file.parent();
    while let Some(d) = dir {
        if d == root {
            break;
        }
        if let Ok(t) = std::fs::read_to_string(d.join("Cargo.toml")) {
            let mut in_pkg = false;
            for l in t.lines() {
                let l = l.trim();
                if l.starts_with('[') {
                    in_pkg = l == "[package]";
                } else if in_pkg
                    && let Some(v) = l
                        .strip_prefix("name")
                        .map(str::trim_start)
                        .and_then(|v| v.strip_prefix('='))
                {
                    return v.trim().trim_matches('"').to_owned();
                }
            }
        }
        dir = d.parent();
    }
    "?".into()
}

pub fn scan_workspace(root: &Path) -> Result<(Vec<Decl>, Vec<Use>), String> {
    let mut files = Vec::new();
    rs_files(&root.join("crates"), &mut files)?;
    rs_files(&root.join("modules"), &mut files)?;
    files.sort();
    let (mut decls, mut uses) = (Vec::new(), Vec::new());
    for f in files {
        let src = std::fs::read_to_string(&f).map_err(|e| format!("read {}: {e}", f.display()))?;
        let rel = f
            .strip_prefix(root)
            .unwrap_or(&f)
            .to_string_lossy()
            .replace('\\', "/");
        let (d, u) = scan_source(&crate_of(root, &f), &rel, &src);
        decls.extend(d);
        uses.extend(u);
    }
    Ok((decls, uses))
}

pub fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let (decls, uses) = scan_workspace(root)?;
    match args.first().map(String::as_str) {
        Some("check") => {
            let r = check(&decls, &uses);
            for w in &r.warnings {
                println!("warning: {w}");
            }
            for e in &r.errors {
                println!("  {e}");
            }
            if r.errors.is_empty() {
                println!(
                    "errors check: ok ({} codes, {} pf_err! sites, {} codes raised from more than one site)",
                    decls.len(),
                    uses.len(),
                    r.shared.len()
                );
                Ok(())
            } else {
                Err(format!("errors check: {} problem(s)", r.errors.len()))
            }
        }
        Some("docs") => {
            let path = root.join("docs/ERRORS.md");
            std::fs::create_dir_all(root.join("docs")).map_err(|e| e.to_string())?;
            std::fs::write(&path, render_docs(&decls))
                .map_err(|e| format!("write {}: {e}", path.display()))?;
            println!("wrote docs/ERRORS.md ({} codes)", decls.len());
            Ok(())
        }
        _ => Err("usage: cargo xtask errors check|docs".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = r##"
//! Docs: define_errors! { DOC_X = ("DOC-X-001", "t", "h", Warn, 500); }
pub mod codes {
    pf_core::define_errors! {
        PACK_FS_READ = ("PACK-FS-001", "Could not read", "Check the \"path\".", Error, 500);
        PACK_SIG_BAD = ("PACK-SIG-002",
            "Bad signature", r#"Check | the "source"."#, Critical, 400);
    }
}
fn a() -> Result<(), PfError> {
    let c = 'x'; let s = "pf_err!(NOT_A_USE";
    /* pf_err!(ALSO_NOT, "x") */
    Err(pf_err!(PACK_FS_READ, "read {}", s; source = e))
}
fn b<'a>(x: &'a str) { let _ = pf_core::pf_err!(codes::PACK_SIG_BAD, "x"); }
#[cfg(test)]
mod tests {
    define_errors! { TEST_ONLY = ("TEST-X-001", "t", "h", Warn, 500); }
    fn t() { pf_err!(UNDECLARED_IN_TEST, "x"); pf_err!(PACK_FS_READ, "y"); }
}
"##;

    #[test]
    fn scan_finds_declarations_and_uses() {
        let (d, u) = scan_source("pf-pack", "crates/pf-pack/src/lib.rs", LIB);
        let names: Vec<&str> = d.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["PACK_FS_READ", "PACK_SIG_BAD"]);
        assert_eq!(d[0].help, "Check the \"path\".");
        assert_eq!(d[1].help, "Check | the \"source\".");
        assert_eq!(
            (d[1].severity.as_str(), d[1].status.as_str(), d[1].line),
            ("Critical", "400", 6)
        );
        let used: Vec<&str> = u.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(used, ["PACK_FS_READ", "PACK_SIG_BAD"]);
        assert_eq!(check(&d, &u), Report::default());
    }

    fn decl(name: &str, code: &str) -> Decl {
        Decl {
            name: name.into(),
            code: code.into(),
            title: "t".into(),
            help: "h".into(),
            severity: "Error".into(),
            status: "500".into(),
            krate: "c".into(),
            file: "f.rs".into(),
            line: 1,
        }
    }

    fn used(name: &str) -> Use {
        Use {
            name: name.into(),
            file: "f.rs".into(),
            line: 2,
        }
    }

    #[test]
    fn code_format() {
        for ok in ["PLEX-UP-001", "ARR2-DB-010", "HOST-MOD-999"] {
            assert!(well_formed(ok), "{ok}");
        }
        for bad in [
            "plex-UP-001",
            "PLEX-U2-001",
            "PLEX-UP-01",
            "PLEX-UP-0001",
            "PLEXUP001",
            "PLEX--001",
            "A-B-C-001",
        ] {
            assert!(!well_formed(bad), "{bad}");
        }
        let r = check(&[decl("A", "a-B-001")], &[used("A")]);
        assert_eq!(r.errors.len(), 1);
    }

    #[test]
    fn duplicate_codes_and_names_fail() {
        let r = check(
            &[decl("A", "X-DB-001"), decl("B", "X-DB-001")],
            &[used("A"), used("B")],
        );
        assert_eq!(r.errors.len(), 1, "{r:?}");
        assert!(r.errors[0].contains("X-DB-001 is declared 2 times"));
        let r = check(
            &[decl("A", "X-DB-001"), decl("A", "X-DB-002")],
            &[used("A")],
        );
        assert_eq!(r.errors.len(), 1, "{r:?}");
    }

    #[test]
    fn unused_and_undeclared_fail() {
        let r = check(
            &[decl("A", "X-DB-001"), decl("B", "X-DB-002")],
            &[used("A"), used("C")],
        );
        assert_eq!(r.errors.len(), 2, "{r:?}");
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("B (X-DB-002) is declared but never raised"))
        );
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("pf_err!(C) names no declared code"))
        );
    }

    #[test]
    fn shared_sites_warn_but_pass() {
        let r = check(&[decl("A", "X-DB-001")], &[used("A"), used("A")]);
        assert!(r.errors.is_empty());
        assert_eq!(r.shared, ["A"]);
        assert_eq!(r.warnings.len(), 1);
    }

    #[test]
    fn docs_table_escapes_pipes() {
        let (d, _) = scan_source("pf-pack", "crates/pf-pack/src/lib.rs", LIB);
        let md = render_docs(&d);
        assert!(md.contains("| `PACK-FS-001` | Could not read | Check the \"path\". | Error | 500 | `pf-pack` | `crates/pf-pack/src/lib.rs` |"));
        assert!(md.contains("Check \\| the"));
    }

    #[test]
    fn macro_definitions_are_not_declarations() {
        let src = r#"
macro_rules! define_errors { ($( $name:ident = ($code:literal) )+) => {} }
macro_rules! pf_err { ($def:expr) => { $crate::pf_err!(@build $def) } }
"#;
        assert_eq!(scan_source("c", "f", src), (vec![], vec![]));
    }
}
