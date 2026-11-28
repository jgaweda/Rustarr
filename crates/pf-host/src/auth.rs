//! Authentication and authorization (ARCH 8): first-run setup, Argon2id passwords, sliding
//! 30-day sessions (cookie `pf_session`, SHA-256 stored), bearer API tokens, CSRF header,
//! roles, login rate limit, security headers.
//!
//! Not built yet: API token management endpoints, trusted reverse-proxy header (P0.8 rest).
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64URL};
use pf_core::{
    PfError, pf_err,
    wire::{Role, UserInfo, headers},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    app::AppState,
    codes::*,
    db::q,
    error::{HostError, HostResult},
};

pub const COOKIE: &str = "pf_session";
const SESSION_MS: i64 = 30 * 24 * 3600 * 1000;
const RATE_WINDOW_MS: i64 = 15 * 60 * 1000;
const RATE_MAX_FAILURES: usize = 5;

/// The signed-in caller. Inserted into request extensions by [`authenticate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
    /// Cookie-authenticated requests are subject to the CSRF check.
    pub via_cookie: bool,
}

impl<S: Send + Sync> FromRequestParts<S> for AuthUser {
    type Rejection = HostError;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, HostError> {
        parts
            .extensions
            .get::<AuthUser>()
            .cloned()
            .ok_or_else(HostError::unauthorized)
    }
}

impl<S: Send + Sync> axum::extract::OptionalFromRequestParts<S> for AuthUser {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Option<Self>, Self::Rejection> {
        Ok(parts.extensions.get::<AuthUser>().cloned())
    }
}

/// Guards mutating and admin routes: 401 signed out, 403 for a viewer.
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

impl<S: Send + Sync> FromRequestParts<S> for AdminUser {
    type Rejection = HostError;
    async fn from_request_parts(parts: &mut Parts, s: &S) -> Result<Self, HostError> {
        let u = AuthUser::from_request_parts(parts, s).await?;
        if u.role == Role::Admin {
            Ok(Self(u))
        } else {
            Err(HostError::forbidden())
        }
    }
}

/// In-memory failure counts per username and per address.
#[derive(Default, Clone)]
pub struct RateLimiter {
    failures: Arc<Mutex<HashMap<String, Vec<i64>>>>,
}

impl RateLimiter {
    fn prune(list: &mut Vec<i64>, now: i64) {
        list.retain(|t| now - t < RATE_WINDOW_MS);
    }
    pub fn blocked(&self, keys: &[String], now: i64) -> bool {
        let mut map = self.failures.lock().unwrap_or_else(|p| p.into_inner());
        keys.iter().any(|k| {
            map.get_mut(k).is_some_and(|l| {
                Self::prune(l, now);
                l.len() >= RATE_MAX_FAILURES
            })
        })
    }
    pub fn fail(&self, keys: &[String], now: i64) {
        let mut map = self.failures.lock().unwrap_or_else(|p| p.into_inner());
        for k in keys {
            let l = map.entry(k.clone()).or_default();
            Self::prune(l, now);
            l.push(now);
        }
    }
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub async fn hash_password(password: String) -> Result<String, PfError> {
    tokio::task::spawn_blocking(move || {
        let salt_bytes: [u8; 16] = rand::random();
        let salt = SaltString::encode_b64(&salt_bytes)
            .map_err(|e| pf_err!(HOST_AUTH_HASH, "salt: {e}"))?;
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| pf_err!(HOST_AUTH_HASH, "hash: {e}"))
    })
    .await
    .map_err(|e| pf_err!(HOST_AUTH_HASH, "join"; source = e))?
}

async fn verify_password(password: String, hash: String) -> bool {
    tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|h| {
            Argon2::default()
                .verify_password(password.as_bytes(), &h)
                .is_ok()
        })
    })
    .await
    .unwrap_or(false)
}

fn cookie_value(h: &HeaderMap, name: &str) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|kv| {
            let (k, v) = kv.trim().split_once('=')?;
            (k == name).then(|| v.to_owned())
        })
}

fn is_https(h: &HeaderMap) -> bool {
    h.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https")
}

fn session_cookie(token: &str, secure: bool) -> String {
    format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_MS / 1000,
        if secure { "; Secure" } else { "" }
    )
}

fn clear_cookie() -> String {
    format!("{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0")
}

fn peer_ip(req_ext: &axum::http::Extensions) -> String {
    req_ext
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string())
        .unwrap_or_else(|| "unknown".into())
}

async fn user_by_session(app: &AppState, token: &str) -> Result<Option<AuthUser>, PfError> {
    let now = app.clock.now_ms();
    let row: Option<(i64, String, String, i64)> = sqlx::query_as(
        "SELECT u.id, u.username, u.role, s.last_seen_at FROM pf_sessions s JOIN pf_users u ON u.id = s.user_id
         WHERE s.id_hash = ? AND s.expires_at > ?",
    )
    .bind(hash_token(token))
    .bind(now)
    .fetch_optional(&app.db.read)
    .await
    .map_err(q("session lookup"))?;
    let Some((id, username, role, last_seen)) = row else {
        return Ok(None);
    };
    // Sliding expiry, written at most once a minute per session.
    if now - last_seen > 60_000 {
        sqlx::query("UPDATE pf_sessions SET last_seen_at = ?, expires_at = ? WHERE id_hash = ?")
            .bind(now)
            .bind(now + SESSION_MS)
            .bind(hash_token(token))
            .execute(&app.db.write)
            .await
            .map_err(q("session touch"))?;
    }
    Ok(Some(AuthUser {
        id,
        username,
        role: Role::parse(&role).unwrap_or(Role::Viewer),
        via_cookie: true,
    }))
}

async fn user_by_api_token(app: &AppState, token: &str) -> Result<Option<AuthUser>, PfError> {
    let row: Option<(i64, i64, String, String)> = sqlx::query_as(
        "SELECT t.id, u.id, u.username, u.role FROM pf_api_tokens t JOIN pf_users u ON u.id = t.user_id WHERE t.token_hash = ?",
    )
    .bind(hash_token(token))
    .fetch_optional(&app.db.read)
    .await
    .map_err(q("token lookup"))?;
    let Some((token_id, id, username, role)) = row else {
        return Ok(None);
    };
    sqlx::query("UPDATE pf_api_tokens SET last_used_at = ? WHERE id = ?")
        .bind(app.clock.now_ms())
        .bind(token_id)
        .execute(&app.db.write)
        .await
        .map_err(q("token touch"))?;
    Ok(Some(AuthUser {
        id,
        username,
        role: Role::parse(&role).unwrap_or(Role::Viewer),
        via_cookie: false,
    }))
}

/// Runs on every request: resolves the caller, enforces CSRF on cookie-authenticated
/// non-GET requests, and adds security headers to the response.
pub async fn authenticate(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    let h = req.headers();
    let bearer = h
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned);
    let cookie = cookie_value(h, COOKIE);
    let user = match (bearer, cookie) {
        (Some(t), _) => user_by_api_token(&app, &t).await,
        (None, Some(c)) => user_by_session(&app, &c).await,
        (None, None) => Ok(None),
    };
    let user = match user {
        Ok(u) => u,
        Err(e) => return with_security_headers(HostError::from(e).into_response()),
    };
    if let Some(u) = &user
        && u.via_cookie
        && !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        && let Err(e) = csrf_ok(req.headers())
    {
        return with_security_headers(e.into_response());
    }
    if let Some(u) = user {
        req.extensions_mut().insert(u);
    }
    with_security_headers(next.run(req).await)
}

/// Pure CSRF rule: `X-PF-Request: 1`, and a present `Origin` must match `Host`.
pub fn csrf_ok(h: &HeaderMap) -> HostResult<()> {
    if h.get(headers::CSRF).and_then(|v| v.to_str().ok()) != Some("1") {
        return Err(HostError::new(
            StatusCode::FORBIDDEN,
            "csrf",
            "Missing X-PF-Request header.",
        ));
    }
    if let Some(origin) = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let host = h
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let origin_host = origin.split_once("://").map(|(_, r)| r).unwrap_or(origin);
        if origin_host != host {
            return Err(HostError::new(
                StatusCode::FORBIDDEN,
                "csrf",
                "Origin does not match.",
            ));
        }
    }
    Ok(())
}

/// The policy every response carries unless a handler set its own (the shell page adds the
/// hashes of its inline boot script, see `static_files`).
pub const BASE_CSP: &str =
    "default-src 'self'; img-src 'self' data: blob: https:; style-src 'self' 'unsafe-inline'";

fn with_security_headers(mut resp: Response) -> Response {
    let h = resp.headers_mut();
    let set = |h: &mut HeaderMap, k: &'static str, v: &str| {
        if let Ok(v) = HeaderValue::from_str(v) {
            h.entry(k).or_insert(v);
        }
    };
    set(h, "content-security-policy", BASE_CSP);
    set(h, "x-content-type-options", "nosniff");
    set(h, "referrer-policy", "same-origin");
    set(h, "x-frame-options", "DENY");
    resp
}

/// Guard for the protected API: everything except `/api/auth/*` and the manifest.
pub async fn require_user(req: Request, next: Next) -> Response {
    if req.extensions().get::<AuthUser>().is_some() {
        next.run(req).await
    } else {
        HostError::unauthorized().into_response()
    }
}

pub async fn needs_setup(app: &AppState) -> Result<bool, PfError> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pf_users")
        .fetch_one(&app.db.read)
        .await
        .map_err(q("count users"))?;
    Ok(n == 0)
}

#[derive(Deserialize)]
pub struct Credentials {
    username: String,
    password: String,
}

async fn create_session(
    app: &AppState,
    user_id: i64,
    h: &HeaderMap,
    ip: &str,
) -> Result<String, PfError> {
    let raw: [u8; 32] = rand::random();
    let token = B64URL.encode(raw);
    let now = app.clock.now_ms();
    sqlx::query("INSERT INTO pf_sessions (id_hash, user_id, created_at, last_seen_at, expires_at, user_agent, ip) VALUES (?, ?, ?, ?, ?, ?, ?)")
        .bind(hash_token(&token))
        .bind(user_id)
        .bind(now)
        .bind(now)
        .bind(now + SESSION_MS)
        .bind(h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|s| s.chars().take(200).collect::<String>()))
        .bind(ip)
        .execute(&app.db.write)
        .await
        .map_err(q("insert session"))?;
    Ok(token)
}

fn user_json(id: i64, username: &str, role: Role) -> UserInfo {
    UserInfo {
        id,
        username: username.to_owned(),
        role,
        prefs: serde_json::json!({}),
    }
}

fn signed_in(token: &str, h: &HeaderMap, user: UserInfo) -> Response {
    let mut resp = Json(user).into_response();
    if let Ok(v) = HeaderValue::from_str(&session_cookie(token, is_https(h))) {
        resp.headers_mut().insert(header::SET_COOKIE, v);
    }
    resp
}

fn validate_new_user(c: &Credentials) -> HostResult<()> {
    let name_ok = (1..=64).contains(&c.username.chars().count())
        && c.username
            .chars()
            .all(|ch| ch.is_alphanumeric() || "._-@".contains(ch));
    if !name_ok {
        return Err(HostError::bad_request(
            "bad_username",
            "Use 1 to 64 letters, digits, dots, dashes or underscores.",
        ));
    }
    if c.password.chars().count() < 8 {
        return Err(HostError::bad_request(
            "weak_password",
            "Use at least 8 characters.",
        ));
    }
    Ok(())
}

/// `POST /api/auth/setup`: creates the first admin. Works only while there are no users.
pub async fn setup(
    State(app): State<AppState>,
    req_headers: HeaderMap,
    ConnectInfoOpt(ip): ConnectInfoOpt,
    Json(c): Json<Credentials>,
) -> HostResult<Response> {
    validate_new_user(&c)?;
    let _guard = app.setup_lock.lock().await;
    if !needs_setup(&app).await? {
        return Err(HostError::new(
            StatusCode::CONFLICT,
            "already_set_up",
            "An admin already exists. Sign in instead.",
        ));
    }
    let hash = hash_password(c.password).await?;
    let id: i64 = sqlx::query_scalar("INSERT INTO pf_users (username, password_hash, role, created_at) VALUES (?, ?, 'admin', ?) RETURNING id")
        .bind(&c.username)
        .bind(hash)
        .bind(app.clock.now_ms())
        .fetch_one(&app.db.write)
        .await
        .map_err(q("insert admin"))?;
    let token = create_session(&app, id, &req_headers, &ip).await?;
    app.audit(
        Some(id),
        "host",
        "auth.setup",
        Some(&c.username),
        serde_json::json!({}),
        true,
    )
    .await;
    Ok(signed_in(
        &token,
        &req_headers,
        user_json(id, &c.username, Role::Admin),
    ))
}

/// `POST /api/auth/login`. Five failures per 15 minutes per username and per address lock
/// further attempts until the window passes.
pub async fn login(
    State(app): State<AppState>,
    req_headers: HeaderMap,
    ConnectInfoOpt(ip): ConnectInfoOpt,
    Json(c): Json<Credentials>,
) -> HostResult<Response> {
    let now = app.clock.now_ms();
    let keys = vec![
        format!("u:{}", c.username.to_lowercase()),
        format!("ip:{ip}"),
    ];
    if app.rate.blocked(&keys, now) {
        return Err(HostError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many failed attempts. Try again in 15 minutes.",
        ));
    }
    let row: Option<(i64, String, String, String)> =
        sqlx::query_as("SELECT id, username, password_hash, role FROM pf_users WHERE username = ?")
            .bind(&c.username)
            .fetch_optional(&app.db.read)
            .await
            .map_err(q("user lookup"))?;
    let ok = match &row {
        Some((_, _, hash, _)) => verify_password(c.password, hash.clone()).await,
        None => {
            // Spend the same time as a real check so usernames cannot be probed.
            let _ = hash_password(c.password).await;
            false
        }
    };
    let Some((id, username, _, role)) = row.filter(|_| ok) else {
        app.rate.fail(&keys, now);
        return Err(HostError::new(
            StatusCode::UNAUTHORIZED,
            "bad_credentials",
            "Wrong username or password.",
        ));
    };
    let token = create_session(&app, id, &req_headers, &ip).await?;
    Ok(signed_in(
        &token,
        &req_headers,
        user_json(id, &username, Role::parse(&role).unwrap_or(Role::Viewer)),
    ))
}

/// `POST /api/auth/logout`
pub async fn logout(State(app): State<AppState>, req_headers: HeaderMap) -> HostResult<Response> {
    if let Some(c) = cookie_value(&req_headers, COOKIE) {
        sqlx::query("DELETE FROM pf_sessions WHERE id_hash = ?")
            .bind(hash_token(&c))
            .execute(&app.db.write)
            .await
            .map_err(q("delete session"))?;
    }
    let mut resp = StatusCode::NO_CONTENT.into_response();
    if let Ok(v) = HeaderValue::from_str(&clear_cookie()) {
        resp.headers_mut().insert(header::SET_COOKIE, v);
    }
    Ok(resp)
}

/// `GET /api/auth/me`
pub async fn me(user: AuthUser) -> Json<UserInfo> {
    Json(user_json(user.id, &user.username, user.role))
}

/// The peer address when the server was started with connect info; "unknown" in tests.
pub struct ConnectInfoOpt(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ConnectInfoOpt {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(peer_ip(&parts.extensions)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_window() {
        let r = RateLimiter::default();
        let k = vec!["u:a".to_owned()];
        for i in 0..5 {
            assert!(!r.blocked(&k, i));
            r.fail(&k, i);
        }
        assert!(r.blocked(&k, 10));
        assert!(!r.blocked(&k, RATE_WINDOW_MS + 10));
    }

    #[test]
    fn csrf_rules() {
        let mut h = HeaderMap::new();
        assert!(csrf_ok(&h).is_err());
        h.insert(headers::CSRF, HeaderValue::from_static("1"));
        h.insert(header::HOST, HeaderValue::from_static("nas:8484"));
        assert!(csrf_ok(&h).is_ok());
        h.insert(header::ORIGIN, HeaderValue::from_static("http://nas:8484"));
        assert!(csrf_ok(&h).is_ok());
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://evil.example"),
        );
        assert!(csrf_ok(&h).is_err());
    }

    #[test]
    fn cookie_flags() {
        let c = session_cookie("t", true);
        assert!(
            c.contains("HttpOnly")
                && c.contains("SameSite=Lax")
                && c.contains("Secure")
                && c.contains("Max-Age=2592000")
        );
        assert!(!session_cookie("t", false).contains("Secure"));
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_static("a=1; pf_session=abc; b=2"),
        );
        assert_eq!(cookie_value(&h, COOKIE).as_deref(), Some("abc"));
    }
}
