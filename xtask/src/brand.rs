//! `cargo xtask brand-check` (ARCH 21.3). The deny list never lives in the repository and a
//! hit never prints the term: only where it is and the term's position in the private list.
use std::path::{Path, PathBuf};

/// Parse a deny list: one term per line or comma separated; `#` lines are comments.
pub fn parse_list(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .flat_map(|l| l.split(','))
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Load the list from `PF_BRAND_DENYLIST` or `PF_BRAND_DENYLIST_FILE` (outside `root`).
pub fn load_list(
    env_list: Option<String>,
    env_file: Option<String>,
    root: &Path,
) -> Result<Vec<String>, String> {
    let text = match (env_list, env_file) {
        (Some(t), _) if !t.trim().is_empty() => t,
        (_, Some(f)) if !f.trim().is_empty() => {
            let p = PathBuf::from(f.trim());
            if crate::inside(root, &p) {
                return Err("PF_BRAND_DENYLIST_FILE points inside the repository; the deny list must never be stored in it".into());
            }
            std::fs::read_to_string(&p).map_err(|e| format!("read PF_BRAND_DENYLIST_FILE: {e}"))?
        }
        _ => {
            return Err("brand-check: no deny list. Set PF_BRAND_DENYLIST (CI secret) or PF_BRAND_DENYLIST_FILE \
                        (a local file outside the repository). The check fails closed without it."
                .into());
        }
    };
    let list = parse_list(&text);
    if list.is_empty() {
        return Err("brand-check: the deny list is empty; refusing to pass".into());
    }
    Ok(list)
}

/// Where a term was found. `Display` never includes the term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub place: String,
    /// 1-based index into the deny list.
    pub term: usize,
}

impl std::fmt::Display for Hit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: deny-listed term #{}", self.place, self.term)
    }
}

/// Mask every deny-listed term inside a location label (a path can itself carry a term).
pub fn redact(label: &str, terms: &[String]) -> String {
    let mut chars: Vec<char> = label.chars().collect();
    let low: Vec<char> = chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    for t in terms {
        let t: Vec<char> = t.chars().collect();
        if t.is_empty() || t.len() > low.len() {
            continue;
        }
        for i in 0..=low.len() - t.len() {
            if low[i..i + t.len()] == t[..] {
                chars[i..i + t.len()].iter_mut().for_each(|c| *c = '*');
            }
        }
    }
    chars.into_iter().collect()
}

fn find_ci(hay: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && hay
            .windows(needle.len())
            .any(|w| w.eq_ignore_ascii_case(needle))
}

fn lower(b: &[u8]) -> Vec<u8> {
    String::from_utf8_lossy(b).to_lowercase().into_bytes()
}

fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|&b| b == 0)
}

/// Printable runs of at least 4 bytes, like `strings`, with their byte offsets.
fn strings(bytes: &[u8]) -> Vec<(usize, &[u8])> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, &b) in bytes.iter().enumerate() {
        let printable = (0x20..0x7f).contains(&b) || b == b'\t' || b >= 0x80;
        match (printable, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                if i - s >= 4 {
                    out.push((s, &bytes[s..i]));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start
        && bytes.len() - s >= 4
    {
        out.push((s, &bytes[s..]));
    }
    out
}

/// Scan one blob: text files report `label:line`, binaries report `label@0xOFFSET`.
pub fn scan_bytes(label: &str, bytes: &[u8], terms: &[String]) -> Vec<Hit> {
    let mut hits = Vec::new();
    let label = &redact(label, terms);
    let needles: Vec<Vec<u8>> = terms.iter().map(|t| t.as_bytes().to_vec()).collect();
    if looks_binary(bytes) {
        for (off, run) in strings(bytes) {
            let run = lower(run);
            for (k, n) in needles.iter().enumerate() {
                if find_ci(&run, n) {
                    hits.push(Hit {
                        place: format!("{label}@0x{off:x}"),
                        term: k + 1,
                    });
                }
            }
        }
    } else {
        for (ln, line) in bytes.split(|&b| b == b'\n').enumerate() {
            let line = lower(line);
            for (k, n) in needles.iter().enumerate() {
                if find_ci(&line, n) {
                    hits.push(Hit {
                        place: format!("{label}:{}", ln + 1),
                        term: k + 1,
                    });
                }
            }
        }
    }
    hits
}

/// Scan a path name itself.
pub fn scan_name(label: &str, terms: &[String]) -> Vec<Hit> {
    let l = label.to_lowercase();
    terms
        .iter()
        .enumerate()
        .filter(|(_, t)| l.contains(t.as_str()))
        .map(|(k, _)| Hit {
            place: format!("{} (path)", redact(label, terms)),
            term: k + 1,
        })
        .collect()
}

/// Scan commit messages given as `(hash, message)`.
pub fn scan_commits(commits: &[(String, String)], terms: &[String]) -> Vec<Hit> {
    let mut hits = Vec::new();
    for (hash, msg) in commits {
        let short = &hash[..hash.len().min(12)];
        for h in scan_bytes(&format!("commit {short}"), msg.as_bytes(), terms) {
            hits.push(h);
        }
    }
    hits
}

/// Scan a `.tar.gz` pack entry by entry (binaries inside are compressed, so scan them unpacked).
pub fn scan_pack(label: &str, path: &Path, terms: &[String]) -> Result<Vec<Hit>, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("open {label}: {e}"))?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let mut hits = Vec::new();
    for e in ar.entries().map_err(|e| format!("read {label}: {e}"))? {
        let mut e = e.map_err(|e| format!("read {label}: {e}"))?;
        let name = e
            .path()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut bytes)
            .map_err(|e| format!("read {label}!{name}: {e}"))?;
        let inner = format!("{label}!{name}");
        hits.extend(scan_name(&inner, terms));
        hits.extend(scan_bytes(&inner, &bytes, terms));
    }
    Ok(hits)
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(out.stdout)
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.filter_map(Result::ok) {
            let p = e.path();
            if p.is_dir() {
                if e.file_name() != "node_modules" {
                    walk_files(&p, out);
                }
            } else {
                out.push(p);
            }
        }
    }
}

/// Built outputs that are not tracked: packs (and the catalog), module binaries, web bundles.
fn build_outputs(root: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![root.join("target/packs"), root.join("web/shell/build")];
    for base in [
        root.join("modules"),
        root.join("web/packages"),
        root.join("web"),
    ] {
        if let Ok(rd) = std::fs::read_dir(&base) {
            for e in rd.filter_map(Result::ok) {
                dirs.push(e.path().join("dist"));
                dirs.push(e.path().join("web/dist"));
            }
        }
    }
    let mut files = Vec::new();
    for d in dirs {
        walk_files(&d, &mut files);
    }
    for profile in ["debug", "release"] {
        if let Ok(rd) = std::fs::read_dir(root.join("target").join(profile)) {
            for e in rd.filter_map(Result::ok) {
                let n = e.file_name().to_string_lossy().into_owned();
                let suffix = std::env::consts::EXE_SUFFIX;
                let is_bin = if suffix.is_empty() {
                    !n.contains('.')
                } else {
                    n.ends_with(suffix)
                };
                if e.path().is_file()
                    && is_bin
                    && (n.starts_with("pf-") || n.starts_with("platform"))
                {
                    files.push(e.path());
                }
            }
        }
    }
    files.sort();
    files.dedup();
    files
}

pub fn run(root: &Path) -> Result<(), String> {
    let terms = load_list(
        std::env::var("PF_BRAND_DENYLIST").ok(),
        std::env::var("PF_BRAND_DENYLIST_FILE").ok(),
        root,
    )?;
    let mut hits = Vec::new();
    // Tracked plus untracked-but-not-ignored, so new files are checked before their first commit.
    let tracked = git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let mut nfiles = 0;
    for name in tracked.split(|&b| b == 0).filter(|n| !n.is_empty()) {
        let rel = String::from_utf8_lossy(name).into_owned();
        hits.extend(scan_name(&rel, &terms));
        if let Ok(bytes) = std::fs::read(root.join(&rel)) {
            nfiles += 1;
            hits.extend(scan_bytes(&rel, &bytes, &terms));
        }
    }
    let log = git(root, &["log", "--format=%H%x00%B%x1e"])?;
    let commits: Vec<(String, String)> = String::from_utf8_lossy(&log)
        .split('\u{1e}')
        .filter_map(|c| c.trim_start().split_once('\0'))
        .map(|(h, m)| (h.to_owned(), m.to_owned()))
        .collect();
    hits.extend(scan_commits(&commits, &terms));
    let outputs = build_outputs(root);
    for p in &outputs {
        let rel = p
            .strip_prefix(root)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/");
        hits.extend(scan_name(&rel, &terms));
        if rel.ends_with(".tar.gz") {
            hits.extend(scan_pack(&rel, p, &terms)?);
        } else if let Ok(bytes) = std::fs::read(p) {
            hits.extend(scan_bytes(&rel, &bytes, &terms));
        }
    }
    if hits.is_empty() {
        println!(
            "brand-check: ok ({} terms, {nfiles} tracked files, {} commits, {} build outputs)",
            terms.len(),
            commits.len(),
            outputs.len()
        );
        Ok(())
    } else {
        for h in &hits {
            println!("  {h}");
        }
        Err(format!("brand-check: {} hit(s)", hits.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TERM: &str = "zorblax";

    fn terms() -> Vec<String> {
        parse_list("# private\nZorblax, other-term\n\n")
    }

    fn printed(hits: &[Hit]) -> String {
        hits.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn list_parsing() {
        assert_eq!(terms(), ["zorblax", "other-term"]);
    }

    #[test]
    fn planted_term_in_a_file_is_found_without_printing_it() {
        let file = "line one\nWelcome to ZORBLAX settings\n";
        let hits = scan_bytes("src/page.svelte", file.as_bytes(), &terms());
        assert_eq!(
            hits,
            [Hit {
                place: "src/page.svelte:2".into(),
                term: 1
            }]
        );
        let out = printed(&hits);
        assert!(out.contains("src/page.svelte:2"));
        assert!(!out.to_lowercase().contains(TERM));
        assert!(scan_bytes("a", b"clean text", &terms()).is_empty());
    }

    #[test]
    fn planted_term_in_a_commit_message_is_found() {
        let commits = vec![
            (
                "0123456789abcdef0123".to_owned(),
                "feat: add things\n".to_owned(),
            ),
            (
                "fedcba9876543210fedc".to_owned(),
                "fix: port the zorBlax poller\n".to_owned(),
            ),
        ];
        let hits = scan_commits(&commits, &terms());
        assert_eq!(hits.len(), 1);
        let out = printed(&hits);
        assert!(out.contains("commit fedcba987654:1"), "{out}");
        assert!(!out.to_lowercase().contains(TERM));
    }

    #[test]
    fn planted_term_in_binary_strings_is_found() {
        let mut bin = vec![0x7f, b'E', b'L', b'F', 0, 0, 1, 2];
        bin.extend_from_slice(b"\0\0config_Zorblax_url\0\x01\x02");
        let hits = scan_bytes("target/release/pf-host", &bin, &terms());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].place, "target/release/pf-host@0xa");
        assert!(!printed(&hits).to_lowercase().contains(TERM));
    }

    #[test]
    fn planted_term_in_a_web_bundle_and_a_pack_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let web = dir.path().join("web");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("entry.js"), "export const t=\"zorblax\";").unwrap();
        let m = pf_pack::parse_manifest(r#"{"id":"demo","name":"Demo","version":"0.1.0","description":"d","kind":"view","host_api":"^1.0"}"#).unwrap();
        let input = pf_pack::PackInput {
            manifest: m,
            binary: None,
            web_dir: Some(web),
        };
        let p = pf_pack::build_pack(&input, dir.path(), "x86_64-linux").unwrap();
        let hits = scan_pack("target/packs/x.tar.gz", &p.path, &terms()).unwrap();
        assert_eq!(hits.len(), 1, "{hits:?}");
        assert_eq!(hits[0].place, "target/packs/x.tar.gz!web/entry.js:1");
        assert!(!printed(&hits).to_lowercase().contains(TERM));
    }

    #[test]
    fn path_names_are_scanned() {
        let hits = scan_name("docs/Zorblax-notes.md", &terms());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].place, "docs/*******-notes.md (path)");
        assert!(!printed(&hits).to_lowercase().contains(TERM));
        let hits = scan_bytes("web/zorblax.js", b"zorblax", &terms());
        assert_eq!(hits[0].place, "web/*******.js:1");
    }

    #[test]
    fn missing_or_empty_list_fails_closed() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(
            load_list(None, None, &root)
                .unwrap_err()
                .contains("fails closed")
        );
        assert!(load_list(Some("  ".into()), None, &root).is_err());
        assert!(load_list(Some("# only a comment".into()), None, &root).is_err());
        let inside = root.join("Cargo.toml").to_string_lossy().into_owned();
        assert!(
            load_list(None, Some(inside), &root)
                .unwrap_err()
                .contains("inside the repository")
        );
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("list.txt");
        std::fs::write(&f, "zorblax\n").unwrap();
        assert_eq!(
            load_list(None, Some(f.to_string_lossy().into_owned()), &root).unwrap(),
            ["zorblax"]
        );
        assert_eq!(
            load_list(Some("a,b".into()), None, &root).unwrap(),
            ["a", "b"]
        );
    }
}
