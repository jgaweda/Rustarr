//! Packs and the catalog (ARCH 3.5). A pack is `pf-mod-<id>-<version>-<platform>.tar.gz`:
//!
//! ```text
//! module.json
//! bin/pf-mod-<id>[.exe]   absent in view and tool packs
//! web/entry.js            optional front-end bundle
//! web/assets/*
//! ```
//!
//! The catalog `index.json` lists every pack with its SHA-256; `index.json.sig` is an Ed25519
//! signature over the exact bytes of `index.json`, so one signature covers every pack.
//! Used by the host (verify, extract) and by xtask (build, index, sign). No IO beyond files.
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Component, Path, PathBuf},
};

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use pf_core::{
    PfError, pf_err,
    wire::{CatalogEntry, CatalogIndex, PackKind, PackTarget, StaticManifest},
};
use sha2::{Digest, Sha256};

pub mod codes {
    pf_core::define_errors! {
        PACK_CFG_MANIFEST_PARSE = ("PACK-CFG-001", "module.json does not parse", "Fix the JSON in the module's module.json.", Error, 400);
        PACK_CFG_MANIFEST_INVALID = ("PACK-CFG-002", "module.json is invalid", "See the detail for the field that is wrong.", Error, 400);
        PACK_FS_READ = ("PACK-FS-001", "Could not read a pack input", "Check the path exists and is readable.", Error, 500);
        PACK_FS_WRITE = ("PACK-FS-002", "Could not write the pack", "Check the output directory is writable.", Error, 500);
        PACK_FS_EXTRACT = ("PACK-FS-003", "Could not unpack the module", "The pack may be damaged. Re-download it.", Error, 500);
        PACK_SAFE_ENTRY = ("PACK-SAFE-001", "The pack contains an unsafe entry", "The pack was refused: it holds an absolute path, a '..' or a link. Report it to the pack author.", Critical, 400);
        PACK_SAFE_SIZE = ("PACK-SAFE-002", "The pack is larger than its catalog entry allows", "The pack was refused. Re-download it, or report the catalog.", Critical, 400);
        PACK_SAFE_CHECKSUM = ("PACK-SAFE-003", "Pack checksum mismatch", "The pack was refused: it does not match the signed catalog. Re-download it.", Critical, 400);
        PACK_SIG_KEY = ("PACK-SIG-001", "Invalid signing or public key", "Keys are base64 of 32 bytes. Regenerate with cargo xtask keygen.", Error, 500);
        PACK_SIG_BAD = ("PACK-SIG-002", "The catalog signature is not valid", "The catalog was refused. Check PF_MODULE_SOURCE points at a trusted catalog.", Critical, 400);
        PACK_CFG_RANGE = ("PACK-CFG-003", "Invalid version range", "Use a semver range such as ^1.0.", Error, 400);
        PACK_CFG_INDEX = ("PACK-CFG-004", "index.json does not parse", "The catalog is damaged or not a catalog. Check PF_MODULE_SOURCE.", Error, 400);
    }
}
use codes::*;

/// The platform key used in catalog targets: `<arch>-<os>`, for example `x86_64-linux`
/// (docs/DECISIONS.md L4).
pub fn current_platform() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

/// File name of a module binary on this platform.
pub fn binary_name(id: &str) -> String {
    format!("pf-mod-{id}{}", std::env::consts::EXE_SUFFIX)
}

pub fn pack_file_name(id: &str, version: &str, platform: &str) -> String {
    format!("pf-mod-{id}-{version}-{platform}.tar.gz")
}

pub fn parse_manifest(text: &str) -> Result<StaticManifest, PfError> {
    let m: StaticManifest = serde_json::from_str(text)
        .map_err(|e| pf_err!(PACK_CFG_MANIFEST_PARSE, "module.json"; source = e))?;
    validate_manifest(&m)?;
    Ok(m)
}

pub fn valid_id(id: &str) -> bool {
    id.len() >= 2
        && id.len() <= 32
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Static checks every pack must pass before it is built or installed.
pub fn validate_manifest(m: &StaticManifest) -> Result<(), PfError> {
    let bad = |msg: String| Err(pf_err!(PACK_CFG_MANIFEST_INVALID, "{msg}"; module = m.id));
    if !valid_id(&m.id) {
        return bad(format!(
            "id {:?} must be 2 to 32 of a-z, 0-9 and single dashes",
            m.id
        ));
    }
    if semver::Version::parse(&m.version).is_err() {
        return bad(format!("version {:?} is not semver", m.version));
    }
    if semver::VersionReq::parse(&m.host_api).is_err() {
        return bad(format!("host_api {:?} is not a semver range", m.host_api));
    }
    if let Some(w) = &m.web_api
        && semver::VersionReq::parse(w).is_err()
    {
        return bad(format!("web_api {w:?} is not a semver range"));
    }
    if m.name.trim().is_empty() {
        return bad("name is empty".into());
    }
    if m.depends_on.iter().any(|d| d == &m.id) {
        return bad("a module cannot depend on itself".into());
    }
    if m.kind != PackKind::View && (!m.nav.is_empty() || !m.widgets.is_empty()) {
        return bad("only view packs declare nav and widgets in module.json; services report them at runtime".into());
    }
    for r in &m.public_routes {
        let reserved = ["/api", "/m/", "/_app", "/healthz"];
        if !r.starts_with('/') || r.len() < 2 || reserved.iter().any(|p| r.starts_with(p)) {
            return bad(format!(
                "public route {r:?} must be a short prefix outside /api, /m, /_app"
            ));
        }
    }
    Ok(())
}

/// True when `version` satisfies `range` (both semver).
pub fn satisfies(range: &str, version: &str) -> Result<bool, PfError> {
    let req = semver::VersionReq::parse(range)
        .map_err(|e| pf_err!(PACK_CFG_RANGE, "range {range:?}"; source = e))?;
    let v = semver::Version::parse(version)
        .map_err(|e| pf_err!(PACK_CFG_RANGE, "version {version:?}"; source = e))?;
    Ok(req.matches(&v))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn sha256_file(path: &Path) -> Result<String, PfError> {
    let mut f = std::fs::File::open(path)
        .map_err(|e| pf_err!(PACK_FS_READ, "open {}", path.display(); source = e))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| pf_err!(PACK_FS_READ, "read {}", path.display(); source = e))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// What goes into one pack.
#[derive(Debug, Clone)]
pub struct PackInput {
    pub manifest: StaticManifest,
    /// The module binary. Required for service packs, forbidden otherwise.
    pub binary: Option<PathBuf>,
    /// A built web bundle directory (containing `entry.js`), if any.
    pub web_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltPack {
    pub path: PathBuf,
    pub file_name: String,
    pub target: PackTarget,
}

/// Write the pack archive into `out_dir` and return its catalog target.
pub fn build_pack(input: &PackInput, out_dir: &Path, platform: &str) -> Result<BuiltPack, PfError> {
    let m = &input.manifest;
    validate_manifest(m)?;
    let has_binary = input.binary.is_some();
    if (m.kind == PackKind::Service) != has_binary {
        return Err(pf_err!(
            PACK_CFG_MANIFEST_INVALID,
            "{} pack {} {} a module binary",
            if has_binary {
                "a non-service"
            } else {
                "a service"
            },
            m.id,
            if has_binary {
                "must not carry"
            } else {
                "needs"
            }
        ));
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| pf_err!(PACK_FS_WRITE, "mkdir {}", out_dir.display(); source = e))?;
    let file_name = pack_file_name(&m.id, &m.version, platform);
    let path = out_dir.join(&file_name);
    let w = |e: std::io::Error| pf_err!(PACK_FS_WRITE, "write {file_name}"; source = e);
    {
        let file = std::fs::File::create(&path).map_err(w)?;
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        tar.follow_symlinks(false);
        let json = serde_json::to_vec_pretty(m).unwrap_or_default();
        append_bytes(&mut tar, "module.json", &json, 0o644).map_err(w)?;
        if let Some(bin) = &input.binary {
            let bytes = std::fs::read(bin)
                .map_err(|e| pf_err!(PACK_FS_READ, "read {}", bin.display(); source = e))?;
            append_bytes(
                &mut tar,
                &format!("bin/{}", binary_name(&m.id)),
                &bytes,
                0o755,
            )
            .map_err(w)?;
        }
        if let Some(web) = &input.web_dir {
            let mut files = Vec::new();
            walk(web, &mut files)
                .map_err(|e| pf_err!(PACK_FS_READ, "read {}", web.display(); source = e))?;
            files.sort();
            for f in files {
                let rel = f
                    .strip_prefix(web)
                    .unwrap_or(&f)
                    .to_string_lossy()
                    .replace('\\', "/");
                let bytes = std::fs::read(&f)
                    .map_err(|e| pf_err!(PACK_FS_READ, "read {}", f.display(); source = e))?;
                append_bytes(&mut tar, &format!("web/{rel}"), &bytes, 0o644).map_err(w)?;
            }
        }
        tar.into_inner().and_then(|gz| gz.finish()).map_err(w)?;
    }
    let size = std::fs::metadata(&path).map_err(w)?.len();
    let sha256 = sha256_file(&path)?;
    Ok(BuiltPack {
        path,
        file_name: file_name.clone(),
        target: PackTarget {
            url: file_name,
            sha256,
            size,
        },
    })
}

fn append_bytes<W: std::io::Write>(
    tar: &mut tar::Builder<W>,
    name: &str,
    bytes: &[u8],
    mode: u32,
) -> std::io::Result<()> {
    let mut h = tar::Header::new_gnu();
    h.set_size(bytes.len() as u64);
    h.set_mode(mode);
    h.set_mtime(0); // reproducible packs
    h.set_entry_type(tar::EntryType::Regular);
    h.set_cksum();
    tar.append_data(&mut h, name, bytes)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let p = e.path();
        let ft = e.file_type()?;
        if ft.is_dir() {
            walk(&p, out)?;
        } else if ft.is_file() {
            out.push(p);
        }
    }
    Ok(())
}

/// Is this archive path safe to create under the destination?
pub fn safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty() && path.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Unpack `archive` into `dest`, refusing absolute paths, `..`, links and anything other
/// than plain files and directories, and stopping once more than `max_unpacked` bytes would
/// be written. Returns the pack's `module.json`.
pub fn extract(archive: &Path, dest: &Path, max_unpacked: u64) -> Result<StaticManifest, PfError> {
    let x = |e: std::io::Error| pf_err!(PACK_FS_EXTRACT, "{}", archive.display(); source = e);
    let file = std::fs::File::open(archive).map_err(x)?;
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
    std::fs::create_dir_all(dest).map_err(x)?;
    let mut total: u64 = 0;
    let mut manifest_text = None;
    for entry in tar.entries().map_err(x)? {
        let mut entry = entry.map_err(x)?;
        let path = entry.path().map_err(x)?.into_owned();
        let kind = entry.header().entry_type();
        if !safe_relative(&path) || !(kind.is_file() || kind.is_dir()) {
            return Err(
                pf_err!(PACK_SAFE_ENTRY, "entry {} ({kind:?})", path.display(); entry = path.display()),
            );
        }
        total = total.saturating_add(entry.header().size().map_err(x)?);
        if total > max_unpacked {
            return Err(
                pf_err!(PACK_SAFE_SIZE, "more than {max_unpacked} bytes"; limit = max_unpacked),
            );
        }
        let target = dest.join(&path);
        if kind.is_dir() {
            std::fs::create_dir_all(&target).map_err(x)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(x)?;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(x)?;
        std::fs::write(&target, &bytes).map_err(x)?;
        #[cfg(unix)]
        if path.starts_with("bin") {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).map_err(x)?;
        }
        if path == Path::new("module.json") {
            manifest_text = Some(String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    let text = manifest_text
        .ok_or_else(|| pf_err!(PACK_CFG_MANIFEST_INVALID, "pack has no module.json"))?;
    parse_manifest(&text)
}

/// Verify a downloaded pack against its signed catalog target before unpacking.
pub fn verify_pack_file(path: &Path, target: &PackTarget) -> Result<(), PfError> {
    let size = std::fs::metadata(path)
        .map_err(|e| pf_err!(PACK_FS_READ, "stat {}", path.display(); source = e))?
        .len();
    if size > target.size {
        return Err(pf_err!(
            PACK_SAFE_SIZE,
            "pack is {size} bytes, catalog allows {}",
            target.size
        ));
    }
    let got = sha256_file(path)?;
    if got != target.sha256 {
        return Err(
            pf_err!(PACK_SAFE_CHECKSUM, "expected {} got {got}", target.sha256; file = path.display()),
        );
    }
    Ok(())
}

// ---------- catalog ----------

pub fn parse_index(bytes: &[u8]) -> Result<CatalogIndex, PfError> {
    serde_json::from_slice(bytes).map_err(|e| pf_err!(PACK_CFG_INDEX, "index.json"; source = e))
}

/// Merge built packs into an index. Entries are sorted by id for stable output.
pub fn make_index(
    generated_at: i64,
    packs: Vec<(StaticManifest, String, PackTarget)>,
) -> CatalogIndex {
    let mut by_id: BTreeMap<String, CatalogEntry> = BTreeMap::new();
    for (manifest, platform, target) in packs {
        let e = by_id
            .entry(manifest.id.clone())
            .or_insert_with(|| CatalogEntry {
                manifest: manifest.clone(),
                targets: BTreeMap::new(),
            });
        e.targets.insert(platform, target);
    }
    CatalogIndex {
        generated_at,
        modules: by_id.into_values().collect(),
    }
}

// ---------- signatures ----------

/// A new key pair as (secret, public), both base64 of 32 bytes.
pub fn generate_keypair() -> (String, String) {
    let secret: [u8; 32] = rand::random();
    let key = SigningKey::from_bytes(&secret);
    (
        B64.encode(secret),
        B64.encode(key.verifying_key().to_bytes()),
    )
}

fn key32(b64: &str) -> Result<[u8; 32], PfError> {
    let bytes = B64
        .decode(b64.trim())
        .map_err(|e| pf_err!(PACK_SIG_KEY, "not base64"; source = e))?;
    bytes
        .try_into()
        .map_err(|_| pf_err!(PACK_SIG_KEY, "key is not 32 bytes"))
}

/// Sign the exact bytes of `index.json`; returns the base64 signature for `index.json.sig`.
pub fn sign(index_bytes: &[u8], secret_b64: &str) -> Result<String, PfError> {
    let key = SigningKey::from_bytes(&key32(secret_b64)?);
    Ok(B64.encode(key.sign(index_bytes).to_bytes()))
}

pub fn verify(index_bytes: &[u8], sig_b64: &str, public_b64: &str) -> Result<(), PfError> {
    let key = VerifyingKey::from_bytes(&key32(public_b64)?)
        .map_err(|e| pf_err!(PACK_SIG_KEY, "public key"; source = e))?;
    let sig_bytes: [u8; 64] = B64
        .decode(sig_b64.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| pf_err!(PACK_SIG_BAD, "signature is not 64 base64 bytes"))?;
    key.verify(index_bytes, &Signature::from_bytes(&sig_bytes))
        .map_err(|e| pf_err!(PACK_SIG_BAD, "signature does not match"; source = e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str) -> StaticManifest {
        parse_manifest(&format!(
            r#"{{ "id": "{id}", "name": "Demo", "version": "0.1.0", "description": "d", "host_api": "^1.0", "web_api": "^1.0" }}"#
        ))
        .unwrap()
    }

    fn build(dir: &Path) -> BuiltPack {
        let bin = dir.join("bin.exe");
        std::fs::write(&bin, b"\x7fELF fake binary").unwrap();
        let web = dir.join("web");
        std::fs::create_dir_all(web.join("assets")).unwrap();
        std::fs::write(web.join("entry.js"), b"export default {}").unwrap();
        std::fs::write(web.join("assets/style.css"), b"a{}").unwrap();
        let input = PackInput {
            manifest: manifest("demo"),
            binary: Some(bin),
            web_dir: Some(web),
        };
        build_pack(&input, &dir.join("out"), "x86_64-linux").unwrap()
    }

    #[test]
    fn catalogue_is_valid() {
        pf_core::errors::check_catalogue(ALL).unwrap();
    }

    #[test]
    fn pack_round_trips_and_verifies() {
        let dir = tempfile::tempdir().unwrap();
        let p = build(dir.path());
        assert_eq!(p.file_name, "pf-mod-demo-0.1.0-x86_64-linux.tar.gz");
        verify_pack_file(&p.path, &p.target).unwrap();
        let dest = dir.path().join("x");
        let m = extract(&p.path, &dest, 10_000_000).unwrap();
        assert_eq!(m.id, "demo");
        assert!(dest.join("bin").join(binary_name("demo")).is_file());
        assert_eq!(
            std::fs::read(dest.join("web/entry.js")).unwrap(),
            b"export default {}"
        );
        // Reproducible: same inputs, same hash.
        assert_eq!(build(dir.path()).target.sha256, p.target.sha256);
    }

    #[test]
    fn a_changed_byte_fails_the_checksum() {
        let dir = tempfile::tempdir().unwrap();
        let p = build(dir.path());
        let mut bytes = std::fs::read(&p.path).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        std::fs::write(&p.path, bytes).unwrap();
        assert_eq!(
            verify_pack_file(&p.path, &p.target).unwrap_err().code(),
            "PACK-SAFE-003"
        );
    }

    #[test]
    fn oversize_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = build(dir.path());
        let small = PackTarget {
            size: 10,
            ..p.target.clone()
        };
        assert_eq!(
            verify_pack_file(&p.path, &small).unwrap_err().code(),
            "PACK-SAFE-002"
        );
        assert_eq!(
            extract(&p.path, &dir.path().join("y"), 5)
                .unwrap_err()
                .code(),
            "PACK-SAFE-002"
        );
    }

    /// Write a tar.gz with one raw entry whose name bypasses the tar crate's own checks.
    fn evil_archive(path: &Path, name: &[u8], kind: tar::EntryType) {
        let file = std::fs::File::create(path).unwrap();
        let gz = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        let mut tar = tar::Builder::new(gz);
        let mut h = tar::Header::new_gnu();
        h.as_old_mut().name[..name.len()].copy_from_slice(name);
        h.set_size(0);
        h.set_mode(0o644);
        h.set_entry_type(kind);
        if kind == tar::EntryType::Symlink {
            h.set_link_name("/etc/passwd").unwrap();
        }
        h.set_cksum();
        tar.append(&h, std::io::empty()).unwrap();
        tar.into_inner().unwrap().finish().unwrap();
    }

    #[test]
    fn unsafe_entries_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let cases: [(&[u8], tar::EntryType); 3] = [
            (b"../escape", tar::EntryType::Regular),
            (b"/abs", tar::EntryType::Regular),
            (b"link", tar::EntryType::Symlink),
        ];
        for (i, (name, kind)) in cases.into_iter().enumerate() {
            let a = dir.path().join(format!("evil{i}.tar.gz"));
            evil_archive(&a, name, kind);
            let err = extract(&a, &dir.path().join(format!("d{i}")), 1_000).unwrap_err();
            assert_eq!(
                err.code(),
                "PACK-SAFE-001",
                "{}",
                String::from_utf8_lossy(name)
            );
        }
        assert!(!dir.path().join("escape").exists());
    }

    #[test]
    fn signatures_cover_the_index() {
        let (secret, public) = generate_keypair();
        let dir = tempfile::tempdir().unwrap();
        let p = build(dir.path());
        let index = make_index(1, vec![(manifest("demo"), "x86_64-linux".into(), p.target)]);
        let bytes = serde_json::to_vec_pretty(&index).unwrap();
        let sig = sign(&bytes, &secret).unwrap();
        verify(&bytes, &sig, &public).unwrap();
        let mut changed = bytes.clone();
        changed[10] ^= 1;
        assert_eq!(
            verify(&changed, &sig, &public).unwrap_err().code(),
            "PACK-SIG-002"
        );
        let (_, other_public) = generate_keypair();
        assert_eq!(
            verify(&bytes, &sig, &other_public).unwrap_err().code(),
            "PACK-SIG-002"
        );
        assert_eq!(parse_index(&bytes).unwrap(), index);
    }

    #[test]
    fn host_api_ranges() {
        assert!(satisfies("^1.0", "1.4.2").unwrap());
        assert!(!satisfies("^1.0", "2.0.0").unwrap());
        assert!(!satisfies("^1.2", "1.1.0").unwrap());
        assert_eq!(
            satisfies("nope", "1.0.0").unwrap_err().code(),
            "PACK-CFG-003"
        );
    }

    #[test]
    fn manifest_validation() {
        let base = manifest("demo");
        let mut m = base.clone();
        m.id = "Bad".into();
        assert!(validate_manifest(&m).is_err());
        let mut m = base.clone();
        m.version = "one".into();
        assert!(validate_manifest(&m).is_err());
        let mut m = base.clone();
        m.public_routes = vec!["/api/x".into()];
        assert!(validate_manifest(&m).is_err());
        let mut m = base;
        m.depends_on = vec!["demo".into()];
        assert!(validate_manifest(&m).is_err());
    }
}
