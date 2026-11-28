//! The master secret and per-module keys (ARCH 6.4). Each module receives
//! HKDF-SHA256(master, module id) in `PF_MODULE_KEY`, so one module cannot decrypt another's
//! secrets.
use std::path::Path;

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use pf_core::{PfError, pf_err};

use crate::codes::*;

#[derive(Clone)]
pub struct MasterKey([u8; 32]);

impl std::fmt::Debug for MasterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MasterKey(***)")
    }
}

impl MasterKey {
    /// `PF_SECRET_KEY` when set; otherwise `<data>/secret.key`, created with mode 0600.
    pub fn load(data_dir: &Path, env_value: Option<&str>) -> Result<Self, PfError> {
        if let Some(v) = env_value {
            return decode(v).ok_or_else(|| {
                pf_err!(HOST_CFG_SECRET, "PF_SECRET_KEY is not base64 of 32 bytes")
            });
        }
        let path = data_dir.join("secret.key");
        let fs = |e: std::io::Error| pf_err!(HOST_FS_KEY, "{}", path.display(); source = e);
        if path.exists() {
            let text = std::fs::read_to_string(&path).map_err(fs)?;
            return decode(&text).ok_or_else(|| {
                pf_err!(HOST_FS_KEY, "{} is not base64 of 32 bytes", path.display())
            });
        }
        let key: [u8; 32] = rand::random();
        write_private(&path, B64.encode(key).as_bytes()).map_err(fs)?;
        Ok(Self(key))
    }

    /// Stable per module, different across modules. Base64 for the environment.
    pub fn module_key(&self, module_id: &str) -> String {
        let hk = hkdf::Hkdf::<sha2::Sha256>::new(Some(b"pf-module-key-v1"), &self.0);
        let mut out = [0u8; 32];
        // 32 bytes is always a valid HKDF-SHA256 output length.
        let _ = hk.expand(module_id.as_bytes(), &mut out);
        B64.encode(out)
    }
}

fn decode(s: &str) -> Option<MasterKey> {
    B64.decode(s.trim()).ok()?.try_into().ok().map(MasterKey)
}

/// Create a file readable only by the owner (0600 on Unix).
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(bytes)
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_file_is_created_once_and_reused() {
        let dir = tempfile::tempdir().unwrap();
        let a = MasterKey::load(dir.path(), None).unwrap();
        let b = MasterKey::load(dir.path(), None).unwrap();
        assert_eq!(a.module_key("plex"), b.module_key("plex"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("secret.key"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn derived_keys_differ_per_module_and_are_stable() {
        let k = MasterKey::load(Path::new("."), Some(&B64.encode([7u8; 32]))).unwrap();
        assert_ne!(k.module_key("plex"), k.module_key("docker"));
        assert_eq!(k.module_key("plex"), k.module_key("plex"));
        assert_eq!(
            MasterKey::load(Path::new("."), Some("short"))
                .unwrap_err()
                .code(),
            "HOST-CFG-002"
        );
    }
}
