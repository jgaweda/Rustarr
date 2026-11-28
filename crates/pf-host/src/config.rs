//! Configuration: environment only, no config file (ARCH 11).
use std::{net::SocketAddr, path::PathBuf};

use pf_core::{PfError, pf_err};

use crate::codes::*;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub log: String,
    pub log_json: bool,
    /// Base64 of 32 bytes; overrides `$PF_DATA_DIR/secret.key`.
    pub secret_key: Option<String>,
    /// Catalog location: `file://<dir>` (http and https arrive with pf-http).
    pub module_source: Option<String>,
    pub allow_unsigned: bool,
    pub disable_modules: Vec<String>,
    /// `production` (default), `staging` or `dev`.
    pub env: String,
    /// Built shell (`web/shell/build`). Unset: a built-in placeholder page is served.
    pub shell_dir: Option<PathBuf>,
    pub host_proc: String,
    pub host_sys: String,
    pub host_root: Option<String>,
    pub docker_host: String,
}

impl Config {
    pub fn from_env() -> Result<Self, PfError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Testable: build from any key lookup.
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, PfError> {
        let s = |k: &str, d: &str| {
            get(k)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| d.to_owned())
        };
        let bind_s = s("PF_BIND", "0.0.0.0:8484");
        let bind = bind_s
            .parse::<SocketAddr>()
            .map_err(|e| pf_err!(HOST_CFG_BIND, "PF_BIND={bind_s}"; source = e))?;
        let shell_dir = get("PF_SHELL_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                let p = PathBuf::from("web/shell/build");
                p.join("index.html").is_file().then_some(p)
            });
        Ok(Self {
            bind,
            data_dir: {
                // Absolute on purpose: module binaries are started with a different working
                // directory, and a relative program path would then fail to resolve (ENOENT).
                let p = PathBuf::from(s("PF_DATA_DIR", "/config"));
                std::path::absolute(&p).unwrap_or(p)
            },
            log: s("PF_LOG", "info"),
            log_json: s("PF_LOG_FORMAT", "text") == "json",
            secret_key: get("PF_SECRET_KEY").filter(|v| !v.is_empty()),
            module_source: get("PF_MODULE_SOURCE").filter(|v| !v.is_empty()),
            allow_unsigned: s("PF_ALLOW_UNSIGNED", "") == "1",
            disable_modules: s("PF_DISABLE_MODULES", "")
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(str::to_owned)
                .collect(),
            env: s("PF_ENV", "production"),
            shell_dir,
            host_proc: s("PF_HOST_PROC", "/proc"),
            host_sys: s("PF_HOST_SYS", "/sys"),
            host_root: get("PF_HOST_ROOT").filter(|v| !v.is_empty()),
            docker_host: s("PF_DOCKER_HOST", "unix:///var/run/docker.sock"),
        })
    }

    pub fn modules_dir(&self) -> PathBuf {
        self.data_dir.join("modules")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn cfg(pairs: &[(&str, &str)]) -> Result<Config, PfError> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).into(), (*v).into()))
            .collect();
        Config::from_lookup(|k| m.get(k).cloned())
    }

    #[test]
    fn defaults() {
        let c = cfg(&[]).unwrap();
        assert_eq!(c.bind.to_string(), "0.0.0.0:8484");
        assert_eq!(c.data_dir, PathBuf::from("/config"));
        assert!(!c.allow_unsigned);
        assert!(c.disable_modules.is_empty());
        assert_eq!(c.env, "production");
    }

    #[test]
    fn invalid_bind_is_a_clear_error() {
        assert_eq!(
            cfg(&[("PF_BIND", "nope")]).unwrap_err().code(),
            "HOST-CFG-001"
        );
    }

    #[test]
    fn lists_and_flags() {
        let c = cfg(&[
            ("PF_DISABLE_MODULES", " plex, ,docker "),
            ("PF_ALLOW_UNSIGNED", "1"),
        ])
        .unwrap();
        assert_eq!(c.disable_modules, vec!["plex", "docker"]);
        assert!(c.allow_unsigned);
    }
}
