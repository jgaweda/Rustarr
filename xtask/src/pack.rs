//! `pack`, `keygen`, `sign` and `dev` (ARCH 3.5 and 15, task P0.5).
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
};

use pf_core::wire::{CatalogIndex, PackKind, PackTarget, StaticManifest};
use pf_pack::{BuiltPack, PackInput};

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
}

fn target_dir(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
}

pub struct PackOpts {
    pub id: Option<String>,
    pub release: bool,
    pub out: PathBuf,
    pub release_catalog: bool,
}

fn read_manifest(dir: &Path) -> Result<StaticManifest, String> {
    let path = dir.join("module.json");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let m = pf_pack::parse_manifest(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir_name = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if m.id != dir_name {
        return Err(format!(
            "{}: id {:?} does not match the directory name {dir_name:?}",
            path.display(),
            m.id
        ));
    }
    Ok(m)
}

/// Build one pack from `modules/<id>`.
fn pack_one(root: &Path, dir: &Path, m: StaticManifest, o: &PackOpts) -> Result<BuiltPack, String> {
    let id = m.id.clone();
    let binary = if m.kind == PackKind::Service {
        let mut cmd = cargo();
        cmd.args(["build", "-p", &format!("pf-mod-{id}")])
            .current_dir(root);
        if o.release {
            cmd.arg("--release");
        }
        let status = cmd.status().map_err(|e| format!("run cargo build: {e}"))?;
        if !status.success() {
            return Err(format!("cargo build -p pf-mod-{id} failed"));
        }
        let profile = if o.release { "release" } else { "debug" };
        let bin = target_dir(root)
            .join(profile)
            .join(pf_pack::binary_name(&id));
        if !bin.is_file() {
            return Err(format!("built binary not found at {}", bin.display()));
        }
        Some(bin)
    } else {
        None
    };
    let web = dir.join("web/dist");
    let web_dir = web.is_dir().then_some(web);
    let input = PackInput {
        manifest: m,
        binary,
        web_dir,
    };
    pf_pack::build_pack(&input, &o.out, &pf_pack::current_platform()).map_err(|e| e.to_string())
}

/// `pf-mod-<id>-<version>-<platform>.tar.gz` back to its platform.
pub fn platform_of(file_name: &str, id: &str, version: &str) -> Option<String> {
    file_name
        .strip_prefix(&format!("pf-mod-{id}-{version}-"))?
        .strip_suffix(".tar.gz")
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
}

/// Read `module.json` out of a pack without unpacking anything else.
pub fn pack_manifest(path: &Path) -> Result<StaticManifest, String> {
    let f = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut ar = tar::Archive::new(flate2::read::GzDecoder::new(f));
    for e in ar
        .entries()
        .map_err(|e| format!("read {}: {e}", path.display()))?
    {
        let mut e = e.map_err(|e| format!("read {}: {e}", path.display()))?;
        if e.path()
            .map(|p| p == Path::new("module.json"))
            .unwrap_or(false)
        {
            let mut s = String::new();
            std::io::Read::read_to_string(&mut e, &mut s)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            return pf_pack::parse_manifest(&s).map_err(|e| format!("{}: {e}", path.display()));
        }
    }
    Err(format!("{} has no module.json", path.display()))
}

/// Index every pack in `dir`. Only the highest version of each module is listed; internal
/// modules are left out of a release catalog.
pub fn index_dir(
    dir: &Path,
    release_catalog: bool,
    generated_at: i64,
) -> Result<CatalogIndex, String> {
    let mut found: Vec<(StaticManifest, String, PackTarget)> = Vec::new();
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.to_string_lossy().ends_with(".tar.gz"))
        .collect();
    names.sort();
    for p in names {
        let m = pack_manifest(&p)?;
        if release_catalog && m.internal {
            continue;
        }
        let file = p
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let Some(platform) = platform_of(&file, &m.id, &m.version) else {
            return Err(format!(
                "{file}: name does not match pf-mod-{}-{}-<platform>.tar.gz",
                m.id, m.version
            ));
        };
        let size = std::fs::metadata(&p).map_err(|e| e.to_string())?.len();
        let sha256 = pf_pack::sha256_file(&p).map_err(|e| e.to_string())?;
        found.push((
            m,
            platform,
            PackTarget {
                url: file,
                sha256,
                size,
            },
        ));
    }
    let mut newest: BTreeMap<String, semver::Version> = BTreeMap::new();
    for (m, _, _) in &found {
        if let Ok(v) = semver::Version::parse(&m.version) {
            let e = newest.entry(m.id.clone()).or_insert_with(|| v.clone());
            if v > *e {
                *e = v;
            }
        }
    }
    found.retain(|(m, _, _)| semver::Version::parse(&m.version).ok().as_ref() == newest.get(&m.id));
    Ok(pf_pack::make_index(generated_at, found))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Write `index.json` (and `index.json.sig` when a key is given). Returns the index path.
pub fn write_index(
    dir: &Path,
    release_catalog: bool,
    key: Option<&str>,
) -> Result<(PathBuf, usize), String> {
    let index = index_dir(dir, release_catalog, now_ms())?;
    let bytes = serde_json::to_vec_pretty(&index).map_err(|e| e.to_string())?;
    let path = dir.join("index.json");
    std::fs::write(&path, &bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    let sig_path = dir.join("index.json.sig");
    if let Some(k) = key {
        let sig = pf_pack::sign(&bytes, k).map_err(|e| e.to_string())?;
        std::fs::write(&sig_path, sig).map_err(|e| format!("write {}: {e}", sig_path.display()))?;
    } else if sig_path.exists() {
        // A stale signature over an older index would only confuse the host.
        std::fs::remove_file(&sig_path)
            .map_err(|e| format!("remove {}: {e}", sig_path.display()))?;
    }
    Ok((path, index.modules.len()))
}

fn signing_key_env() -> Option<String> {
    std::env::var("PF_SIGNING_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
}

pub fn run_pack(root: &Path, o: &PackOpts) -> Result<(), String> {
    let mut dirs = crate::boundaries::module_dirs(root)?;
    if let Some(id) = &o.id {
        dirs.retain(|d| d.file_name().is_some_and(|n| n == id.as_str()));
        if dirs.is_empty() {
            return Err(format!(
                "no module {id:?} under modules/ (expected modules/{id}/module.json)"
            ));
        }
    }
    for dir in &dirs {
        let m = read_manifest(dir)?;
        if o.release_catalog && m.internal {
            println!("skip {} (internal)", m.id);
            continue;
        }
        let p = pack_one(root, dir, m, o)?;
        println!(
            "packed {} ({} bytes, sha256 {})",
            p.file_name, p.target.size, p.target.sha256
        );
    }
    let key = signing_key_env();
    let (path, n) = write_index(&o.out, o.release_catalog, key.as_deref())?;
    let rel = path
        .strip_prefix(root)
        .unwrap_or(&path)
        .display()
        .to_string()
        .replace('\\', "/");
    println!(
        "wrote {rel} ({n} modules, platform {}){}",
        pf_pack::current_platform(),
        if key.is_some() {
            " and index.json.sig"
        } else {
            ""
        }
    );
    Ok(())
}

pub fn run_keygen(root: &Path, out: &Path, force: bool) -> Result<(), String> {
    if crate::inside(root, out) {
        return Err(format!(
            "{} is inside the repository; keep the secret key outside it",
            out.display()
        ));
    }
    if out.exists() && !force {
        return Err(format!(
            "{} exists (use --force to overwrite)",
            out.display()
        ));
    }
    let (secret, public) = pf_pack::generate_keypair();
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    std::fs::write(out, format!("{secret}\n"))
        .map_err(|e| format!("write {}: {e}", out.display()))?;
    println!(
        "secret key written to {} (store it as the PF_SIGNING_KEY secret)",
        out.display()
    );
    println!("public key: {public}");
    Ok(())
}

pub fn run_sign(index: &Path, key_file: Option<&Path>) -> Result<(), String> {
    let key = match (signing_key_env(), key_file) {
        (_, Some(f)) => {
            std::fs::read_to_string(f).map_err(|e| format!("read {}: {e}", f.display()))?
        }
        (Some(k), None) => k,
        (None, None) => return Err("no key: set PF_SIGNING_KEY or pass --key-file PATH".into()),
    };
    let bytes = std::fs::read(index).map_err(|e| format!("read {}: {e}", index.display()))?;
    pf_pack::parse_index(&bytes).map_err(|e| e.to_string())?;
    let sig = pf_pack::sign(&bytes, key.trim()).map_err(|e| e.to_string())?;
    let mut sig_path = index.as_os_str().to_owned();
    sig_path.push(".sig");
    let sig_path = PathBuf::from(sig_path);
    std::fs::write(&sig_path, sig).map_err(|e| format!("write {}: {e}", sig_path.display()))?;
    println!("wrote {}", sig_path.display());
    Ok(())
}

/// The environment `cargo xtask dev` gives the host.
pub fn dev_env(packs: &Path, port: u16) -> Vec<(&'static str, String)> {
    let p = packs.to_string_lossy().replace('\\', "/");
    let url = if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    };
    vec![
        ("PF_DATA_DIR", ".dev-data".into()),
        ("PF_MODULE_SOURCE", url),
        ("PF_ALLOW_UNSIGNED", "1".into()),
        ("PF_BIND", format!("127.0.0.1:{port}")),
        ("PF_ENV", "dev".into()),
    ]
}

/// Returns the host's exit code.
pub fn run_dev(root: &Path, port: u16) -> Result<i32, String> {
    let out = target_dir(root).join("packs");
    run_pack(
        root,
        &PackOpts {
            id: None,
            release: false,
            out: out.clone(),
            release_catalog: false,
        },
    )?;
    let abs = std::fs::canonicalize(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let abs = PathBuf::from(abs.to_string_lossy().trim_start_matches(r"\\?\"));
    let mut cmd = cargo();
    cmd.args(["run", "-p", "pf-host"]).current_dir(root);
    for (k, v) in dev_env(&abs, port) {
        println!("{k}={v}");
        cmd.env(k, v);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("run cargo run -p pf-host: {e}"))?;
    Ok(status.code().unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str, version: &str, internal: bool) -> StaticManifest {
        pf_pack::parse_manifest(&format!(
            r#"{{"id":"{id}","name":"N","version":"{version}","description":"d","kind":"view","host_api":"^1.0","internal":{internal}}}"#
        ))
        .unwrap()
    }

    fn build(dir: &Path, id: &str, version: &str, internal: bool, platform: &str) {
        let web = dir.join(format!("web-{id}"));
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("entry.js"), "export default {}").unwrap();
        let input = PackInput {
            manifest: manifest(id, version, internal),
            binary: None,
            web_dir: Some(web),
        };
        pf_pack::build_pack(&input, &dir.join("packs"), platform).unwrap();
    }

    #[test]
    fn platform_is_read_back_from_the_file_name() {
        assert_eq!(
            platform_of("pf-mod-dl-x-0.1.0-x86_64-linux.tar.gz", "dl-x", "0.1.0").as_deref(),
            Some("x86_64-linux")
        );
        assert_eq!(
            platform_of("pf-mod-dl-x-0.1.0-.tar.gz", "dl-x", "0.1.0"),
            None
        );
        assert_eq!(
            platform_of("pf-mod-other-0.1.0-x.tar.gz", "dl-x", "0.1.0"),
            None
        );
    }

    #[test]
    fn index_lists_newest_packs_and_drops_internal_in_release() {
        let dir = tempfile::tempdir().unwrap();
        build(dir.path(), "alpha", "0.1.0", false, "x86_64-linux");
        build(dir.path(), "alpha", "0.2.0", false, "x86_64-linux");
        build(dir.path(), "alpha", "0.2.0", false, "aarch64-linux");
        build(dir.path(), "demo", "0.1.0", true, "x86_64-linux");
        let packs = dir.path().join("packs");
        let idx = index_dir(&packs, false, 7).unwrap();
        assert_eq!(idx.generated_at, 7);
        let ids: Vec<&str> = idx.modules.iter().map(|e| e.manifest.id.as_str()).collect();
        assert_eq!(ids, ["alpha", "demo"]);
        assert_eq!(idx.modules[0].manifest.version, "0.2.0");
        assert_eq!(
            idx.modules[0].targets.keys().collect::<Vec<_>>(),
            ["aarch64-linux", "x86_64-linux"]
        );
        let t = &idx.modules[0].targets["x86_64-linux"];
        pf_pack::verify_pack_file(&packs.join(&t.url), t).unwrap();
        let rel = index_dir(&packs, true, 7).unwrap();
        assert_eq!(rel.modules.len(), 1);
    }

    #[test]
    fn written_index_is_signed_when_a_key_is_given() {
        let dir = tempfile::tempdir().unwrap();
        build(dir.path(), "alpha", "0.1.0", false, "x86_64-linux");
        let packs = dir.path().join("packs");
        let (secret, public) = pf_pack::generate_keypair();
        let (path, n) = write_index(&packs, false, Some(&secret)).unwrap();
        assert_eq!(n, 1);
        let bytes = std::fs::read(&path).unwrap();
        let sig = std::fs::read_to_string(packs.join("index.json.sig")).unwrap();
        pf_pack::verify(&bytes, &sig, &public).unwrap();
        // Unsigned rewrite removes the stale signature.
        write_index(&packs, false, None).unwrap();
        assert!(!packs.join("index.json.sig").exists());
        // `sign` over the file gives a verifying signature too.
        let kf = dir.path().join("key");
        std::fs::write(&kf, format!("{secret}\n")).unwrap();
        run_sign(&path, Some(&kf)).unwrap();
        let sig = std::fs::read_to_string(packs.join("index.json.sig")).unwrap();
        pf_pack::verify(&std::fs::read(&path).unwrap(), &sig, &public).unwrap();
    }

    #[test]
    fn keygen_refuses_the_repository() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert!(
            run_keygen(&root, &root.join("secret.key"), false)
                .unwrap_err()
                .contains("inside the repository")
        );
        assert!(run_keygen(&root, &root.join("target/nested/secret.key"), false).is_err());
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("k/secret.key");
        run_keygen(&root, &out, false).unwrap();
        let secret = std::fs::read_to_string(&out).unwrap();
        pf_pack::sign(b"x", secret.trim()).unwrap();
        assert!(
            run_keygen(&root, &out, false).is_err(),
            "must not overwrite"
        );
    }

    #[test]
    fn dev_env_points_at_the_packs() {
        let env = dev_env(Path::new(r"C:\repo\target\packs"), 9000);
        let get = |k: &str| {
            env.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        assert_eq!(get("PF_MODULE_SOURCE"), "file:///C:/repo/target/packs");
        assert_eq!(get("PF_BIND"), "127.0.0.1:9000");
        assert_eq!(get("PF_ALLOW_UNSIGNED"), "1");
        assert_eq!(get("PF_ENV"), "dev");
        assert_eq!(
            dev_env(Path::new("/r/target/packs"), 1)[1].1,
            "file:///r/target/packs"
        );
    }
}
