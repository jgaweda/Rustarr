//! Error codes that identify the failing function (ARCH section 17, decision D11).
//!
//! Ported from `docs/platform/reference/errors_proto`. Every crate declares its codes once
//! with [`define_errors!`] and raises each code at exactly one site with [`pf_err!`].
//!
//! ```
//! use pf_core::{define_errors, pf_err, PfError};
//! define_errors! {
//!     DEMO_UP_TIMEOUT = ("DEMO-UP-001", "Upstream did not answer in time",
//!         "Check the URL and that the service is running.", Warn, 502);
//! }
//! fn fetch() -> Result<(), PfError> {
//!     Err(pf_err!(DEMO_UP_TIMEOUT, "no answer after {} ms", 5000; attempt = 3))
//! }
//! assert_eq!(fetch().unwrap_err().code(), "DEMO-UP-001");
//! ```
use std::fmt;

use serde::Serialize;

use crate::wire::ErrorBody;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Warn,
    Error,
    Critical,
}

/// One catalogue entry. `code` is stable forever once released.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ErrorDef {
    /// `<OWNER>-<AREA>-<NNN>`, for example `PLEX-UP-001`.
    pub code: &'static str,
    /// Short and user facing.
    pub title: &'static str,
    /// What the owner should check.
    pub help: &'static str,
    pub severity: Severity,
    pub http_status: u16,
}

/// Where and why. Created only by [`pf_err!`], so the location is always captured.
#[derive(Debug)]
pub struct PfError {
    pub def: &'static ErrorDef,
    /// Full path of the enclosing function, resolved at compile time.
    pub function: &'static str,
    pub file: &'static str,
    pub line: u32,
    /// Internal detail. Shown to admins only. Never put a secret here.
    pub detail: String,
    pub fields: Vec<(&'static str, String)>,
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl fmt::Display for PfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} ({}) at {}",
            self.def.code, self.def.title, self.detail, self.function
        )
    }
}

impl std::error::Error for PfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

impl PfError {
    pub fn code(&self) -> &'static str {
        self.def.code
    }

    /// The chain of codes from this error down through its sources: outermost first.
    pub fn code_chain(&self) -> Vec<&'static str> {
        let mut out = vec![self.def.code];
        let mut cur = self
            .source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static));
        while let Some(e) = cur {
            if let Some(h) = e.downcast_ref::<PfError>() {
                out.push(h.def.code);
            }
            cur = e.source();
        }
        out
    }

    /// Emit exactly one structured log event for this error. Call this only where the error
    /// is handled (route layer, poller, job runner); intermediate layers wrap, they do not log.
    pub fn log(&self) {
        let chain = self.code_chain().join(">");
        let fields = serde_json::to_string(
            &self
                .fields
                .iter()
                .cloned()
                .collect::<std::collections::BTreeMap<_, _>>(),
        )
        .unwrap_or_default();
        let source = self
            .source
            .as_ref()
            .map(|s| s.to_string())
            .unwrap_or_default();
        match self.def.severity {
            Severity::Warn => tracing::warn!(
                code = self.def.code, chain = %chain, function = self.function,
                file = self.file, line = self.line, fields = %fields, source = %source,
                "{}", self.detail
            ),
            _ => tracing::error!(
                code = self.def.code, chain = %chain, function = self.function,
                file = self.file, line = self.line, fields = %fields, source = %source,
                "{}", self.detail
            ),
        }
    }

    /// The public error body. `detail` is included only for admins (ARCH 17.1).
    pub fn to_body(&self, request_id: Option<String>, include_detail: bool) -> ErrorBody {
        ErrorBody {
            code: self.def.code.to_owned(),
            message: self.def.title.to_owned(),
            title: Some(self.def.title.to_owned()),
            help: Some(self.def.help.to_owned()),
            chain: self.code_chain().into_iter().map(str::to_owned).collect(),
            request_id,
            details: if include_detail {
                serde_json::json!({ "detail": self.detail, "function": self.function })
            } else {
                serde_json::json!({})
            },
        }
    }
}

/// Name of the enclosing function, resolved at compile time.
#[macro_export]
macro_rules! function_name {
    () => {{
        fn __f() {}
        fn type_name_of<T>(_: T) -> &'static str {
            ::std::any::type_name::<T>()
        }
        let name = type_name_of(__f);
        let name = name.strip_suffix("::__f").unwrap_or(name);
        name.trim_end_matches("::{{closure}}")
    }};
}

/// Declare a crate's error catalogue. Also generates `ALL` for the registry and docs.
///
/// Use it inside a dedicated `mod codes` (or similar) so `ALL` does not clash.
#[macro_export]
macro_rules! define_errors {
    ($( $name:ident = ($code:literal, $title:literal, $help:literal, $sev:ident, $status:literal); )+) => {
        $( pub static $name: $crate::errors::ErrorDef = $crate::errors::ErrorDef {
            code: $code, title: $title, help: $help,
            severity: $crate::errors::Severity::$sev, http_status: $status }; )+
        /// Every code this crate declares (for `cargo xtask errors` and `/api/shell/errors`).
        pub static ALL: &[&$crate::errors::ErrorDef] = &[ $( &$name ),+ ];
    };
}

/// Raise a coded error: `pf_err!(DEF, "detail {}", x; key = value, ...; source = err)`.
#[macro_export]
macro_rules! pf_err {
    ($def:expr, $($fmt:tt)+) => { $crate::pf_err!(@build $def, [], None, $($fmt)+) };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* $(,)?) => {
        $crate::errors::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k), $v.to_string())),*], source: $src }
    };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* ; source = $s:expr) => {
        $crate::errors::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k), $v.to_string())),*], source: Some(Box::new($s)) }
    };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* ; $($k2:ident = $v2:expr),+ $(; source = $s:expr)?) => {
        $crate::errors::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k2), $v2.to_string())),+],
            source: $crate::pf_err!(@src $($s)?) }
    };
    (@src) => { None };
    (@src $s:expr) => { Some(Box::new($s)) };
}

/// Checks a list of definitions: unique and well formed. Used by each crate's own test.
pub fn check_catalogue(defs: &[&ErrorDef]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    for d in defs {
        if !seen.insert(d.code) {
            return Err(format!("duplicate code {}", d.code));
        }
        let parts: Vec<_> = d.code.split('-').collect();
        let ok = parts.len() == 3
            && !parts[0].is_empty()
            && parts[0]
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && !parts[1].is_empty()
            && parts[1].chars().all(|c| c.is_ascii_uppercase())
            && parts[2].len() == 3
            && parts[2].chars().all(|c| c.is_ascii_digit());
        if !ok {
            return Err(format!("malformed code {}", d.code));
        }
        if !(400..=599).contains(&d.http_status) {
            return Err(format!(
                "{} has a non-error status {}",
                d.code, d.http_status
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod codes {
        crate::define_errors! {
            PLEX_UP_TIMEOUT = ("PLEX-UP-001", "Plex did not answer in time", "Check the Plex URL and that the server is running.", Warn, 502);
            PLEX_COL_SESSIONS = ("PLEX-COL-001", "Could not refresh Plex sessions", "See the chained code for the cause.", Error, 500);
        }
    }
    use codes::*;

    fn http_get(url: &str) -> Result<String, PfError> {
        Err(
            crate::pf_err!(PLEX_UP_TIMEOUT, "no response after {} ms", 5000; url = url, attempt = 3),
        )
    }
    fn fetch_sessions() -> Result<String, PfError> {
        http_get("http://plex.local/status/sessions").map_err(
            |e| crate::pf_err!(PLEX_COL_SESSIONS, "poll failed"; connection = 7; source = e),
        )
    }

    #[test]
    fn error_names_function_code_and_chain() {
        let err = fetch_sessions().unwrap_err();
        assert_eq!(err.code(), "PLEX-COL-001");
        assert!(
            err.function.ends_with("tests::fetch_sessions"),
            "{}",
            err.function
        );
        assert_eq!(err.code_chain(), vec!["PLEX-COL-001", "PLEX-UP-001"]);
        let inner = err
            .source
            .as_ref()
            .unwrap()
            .downcast_ref::<PfError>()
            .unwrap();
        assert!(
            inner.function.ends_with("tests::http_get"),
            "{}",
            inner.function
        );
        assert_eq!(
            inner.fields[0],
            ("url", "http://plex.local/status/sessions".to_string())
        );
        assert_eq!(inner.detail, "no response after 5000 ms");
        err.log();
    }

    #[test]
    fn body_hides_detail_from_non_admins() {
        let err = fetch_sessions().unwrap_err();
        let public = err.to_body(Some("r1".into()), false);
        assert_eq!(public.code, "PLEX-COL-001");
        assert_eq!(public.chain, vec!["PLEX-COL-001", "PLEX-UP-001"]);
        assert_eq!(public.details, serde_json::json!({}));
        let admin = err.to_body(None, true);
        assert_eq!(admin.details["detail"], "poll failed");
    }

    #[test]
    fn codes_are_unique_and_well_formed() {
        check_catalogue(ALL).unwrap();
        static BAD: ErrorDef = ErrorDef {
            code: "PLEX-UP-1",
            title: "",
            help: "",
            severity: Severity::Warn,
            http_status: 500,
        };
        assert!(check_catalogue(&[&BAD]).is_err());
        assert!(check_catalogue(&[&PLEX_UP_TIMEOUT, &PLEX_UP_TIMEOUT]).is_err());
    }
}
