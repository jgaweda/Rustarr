//! Error codes that identify the failing function. In the real project this lives in
//! `pf-sdk::errors`; every crate declares its codes with `define_errors!` and raises them
//! with `pf_err!`.
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Severity { Warn, Error, Critical }

/// One catalogue entry. `code` is stable forever once released.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ErrorDef {
    pub code: &'static str,       // "PLEX-UP-001"
    pub title: &'static str,      // short, user facing
    pub help: &'static str,       // what to check
    pub severity: Severity,
    pub http_status: u16,
}

/// Where and why. Created only by `pf_err!`, so location is always captured.
#[derive(Debug)]
pub struct PfError {
    pub def: &'static ErrorDef,
    pub function: &'static str,   // "errors_proto::tests::fetch_sessions"
    pub file: &'static str,
    pub line: u32,
    pub detail: String,
    pub fields: Vec<(&'static str, String)>,
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

impl fmt::Display for PfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {} ({}) at {}", self.def.code, self.def.title, self.detail, self.function)
    }
}
impl std::error::Error for PfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source.as_deref().map(|e| e as &(dyn std::error::Error + 'static))
    }
}

impl PfError {
    /// The chain of codes from this error down through its sources: outermost first.
    pub fn code_chain(&self) -> Vec<&'static str> {
        let mut out = vec![self.def.code];
        let mut cur = self.source.as_deref().map(|e| e as &(dyn std::error::Error + 'static));
        while let Some(e) = cur {
            if let Some(h) = e.downcast_ref::<PfError>() { out.push(h.def.code); }
            cur = e.source();
        }
        out
    }
    /// Emit exactly one structured log event for this error.
    pub fn log(&self) {
        let chain = self.code_chain().join(">");
        let fields = serde_json::to_string(&self.fields.iter().cloned().collect::<std::collections::BTreeMap<_, _>>()).unwrap_or_default();
        match self.def.severity {
            Severity::Warn => tracing::warn!(code = self.def.code, chain = %chain, function = self.function, file = self.file, line = self.line, fields = %fields, "{}", self.detail),
            _ => tracing::error!(code = self.def.code, chain = %chain, function = self.function, file = self.file, line = self.line, fields = %fields, "{}", self.detail),
        }
    }
}

/// Name of the enclosing function, resolved at compile time.
#[macro_export]
macro_rules! function_name {
    () => {{
        fn __f() {}
        fn type_name_of<T>(_: T) -> &'static str { std::any::type_name::<T>() }
        let name = type_name_of(__f);
        let name = name.strip_suffix("::__f").unwrap_or(name);
        name.trim_end_matches("::{{closure}}")
    }};
}

/// Declare a crate's error catalogue. Also generates `ALL` for the registry and docs.
#[macro_export]
macro_rules! define_errors {
    ($( $name:ident = ($code:literal, $title:literal, $help:literal, $sev:ident, $status:literal); )+) => {
        $( pub static $name: $crate::ErrorDef = $crate::ErrorDef {
            code: $code, title: $title, help: $help, severity: $crate::Severity::$sev, http_status: $status }; )+
        pub static ALL: &[&$crate::ErrorDef] = &[ $( &$name ),+ ];
    };
}

/// Raise a coded error. `pf_err!(DEF, "detail {}", x; key = value, ...; source = err)`.
#[macro_export]
macro_rules! pf_err {
    ($def:expr, $($fmt:tt)+) => { $crate::pf_err!(@build $def, [], None, $($fmt)+) };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* $(,)?) => {
        $crate::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k), $v.to_string())),*], source: $src }
    };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* ; source = $s:expr) => {
        $crate::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k), $v.to_string())),*], source: Some(Box::new($s)) }
    };
    (@build $def:expr, [$(($k:ident, $v:expr))*], $src:expr, $fmt:literal $(, $arg:expr)* ; $($k2:ident = $v2:expr),+ $(; source = $s:expr)?) => {
        $crate::PfError { def: &$def, function: $crate::function_name!(), file: file!(), line: line!(),
            detail: format!($fmt $(, $arg)*), fields: vec![$((stringify!($k2), $v2.to_string())),+],
            source: { #[allow(unused_mut)] let mut s: Option<Box<dyn std::error::Error + Send + Sync>> = None; $( s = Some(Box::new($s)); )? s } }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    define_errors! {
        PLEX_UP_TIMEOUT = ("PLEX-UP-001", "Plex did not answer in time", "Check the Plex URL and that the server is running.", Warn, 502);
        PLEX_COL_SESSIONS = ("PLEX-COL-001", "Could not refresh Plex sessions", "See the chained code for the cause.", Error, 500);
    }

    fn http_get(url: &str) -> Result<String, PfError> {
        Err(pf_err!(PLEX_UP_TIMEOUT, "no response after {} ms", 5000; url = url, attempt = 3))
    }
    async fn fetch_sessions() -> Result<String, PfError> {
        http_get("http://plex.local/status/sessions")
            .map_err(|e| pf_err!(PLEX_COL_SESSIONS, "poll failed"; connection = 7; source = e))
    }

    #[test]
    fn error_names_function_code_and_chain() {
        let rt = std::future::IntoFuture::into_future(fetch_sessions());
        let err = futures_lite_block_on(rt).unwrap_err();
        assert_eq!(err.def.code, "PLEX-COL-001");
        assert!(err.function.ends_with("tests::fetch_sessions"), "{}", err.function);
        assert_eq!(err.code_chain(), vec!["PLEX-COL-001", "PLEX-UP-001"]);
        let inner = err.source.as_ref().unwrap().downcast_ref::<PfError>().unwrap();
        assert!(inner.function.ends_with("tests::http_get"), "{}", inner.function);
        assert_eq!(inner.fields[0], ("url", "http://plex.local/status/sessions".to_string()));
        assert_eq!(inner.detail, "no response after 5000 ms");
        err.log();
    }

    #[test]
    fn codes_are_unique_and_well_formed() {
        let mut seen = std::collections::HashSet::new();
        for d in ALL {
            assert!(seen.insert(d.code), "duplicate {}", d.code);
            let parts: Vec<_> = d.code.split('-').collect();
            assert!(parts.len() == 3 && parts[2].len() == 3 && parts[2].chars().all(|c| c.is_ascii_digit()), "{}", d.code);
        }
    }

    // Minimal executor so the prototype needs no async runtime.
    fn futures_lite_block_on<F: std::future::Future>(f: F) -> F::Output {
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
        fn raw() -> RawWaker { RawWaker::new(std::ptr::null(), &RawWakerVTable::new(|_| raw(), |_| {}, |_| {}, |_| {})) }
        let waker = unsafe { Waker::from_raw(raw()) };
        let mut f = std::pin::pin!(f);
        loop { if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(&waker)) { return v; } }
    }
}
