//! The host database `$PF_DATA_DIR/platform.db` (ARCH 5). Same rules as module databases:
//! WAL, one writer, read-only readers, forward-only migrations, refuse a newer schema.
use std::{path::Path, str::FromStr, time::Duration};

use pf_core::{PfError, pf_err};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::codes::*;

#[derive(Clone, Debug)]
pub struct HostDb {
    pub read: SqlitePool,
    pub write: SqlitePool,
}

/// Append only. Never edit a released entry.
static MIGRATIONS: &[(i64, &str, &str)] = &[(
    1,
    "init",
    "CREATE TABLE pf_installed (id TEXT PRIMARY KEY, version TEXT NOT NULL, state TEXT NOT NULL,
       enabled_at INTEGER NOT NULL, last_error TEXT, data_kept INTEGER NOT NULL DEFAULT 0);
     CREATE TABLE pf_users (id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE COLLATE NOCASE,
       password_hash TEXT NOT NULL, role TEXT NOT NULL CHECK (role IN ('admin','viewer')),
       prefs_json TEXT NOT NULL DEFAULT '{}', created_at INTEGER NOT NULL);
     CREATE TABLE pf_sessions (id_hash BLOB PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES pf_users(id) ON DELETE CASCADE,
       created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL,
       user_agent TEXT, ip TEXT) WITHOUT ROWID;
     CREATE TABLE pf_api_tokens (id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES pf_users(id) ON DELETE CASCADE,
       name TEXT NOT NULL, token_hash BLOB NOT NULL UNIQUE, created_at INTEGER NOT NULL, last_used_at INTEGER);
     CREATE TABLE pf_audit (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, user_id INTEGER, module TEXT NOT NULL,
       action TEXT NOT NULL, target TEXT, detail_json TEXT NOT NULL DEFAULT '{}', ok INTEGER NOT NULL);
     CREATE INDEX pf_audit_at ON pf_audit (at DESC);
     CREATE TABLE pf_notifications (id INTEGER PRIMARY KEY, at INTEGER NOT NULL, module TEXT NOT NULL,
       level TEXT NOT NULL CHECK (level IN ('info','success','warning','error')),
       title TEXT NOT NULL, body TEXT, link TEXT, dedupe_key TEXT, read_at INTEGER);
     CREATE INDEX pf_notifications_at ON pf_notifications (at DESC);
     CREATE UNIQUE INDEX pf_notifications_dedupe ON pf_notifications (module, dedupe_key)
       WHERE dedupe_key IS NOT NULL AND read_at IS NULL;
     CREATE TABLE pf_settings (module TEXT NOT NULL, key TEXT NOT NULL, value_json TEXT NOT NULL,
       updated_at INTEGER NOT NULL, PRIMARY KEY (module, key)) WITHOUT ROWID;",
)];

pub async fn open(path: &Path) -> Result<HostDb, PfError> {
    let url = format!("sqlite://{}", path.display());
    let opts = SqliteConnectOptions::from_str(&url)
        .map_err(|e| pf_err!(HOST_DB_OPEN, "bad path {}", path.display(); source = e))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let write = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .map_err(|e| pf_err!(HOST_DB_OPEN, "writer"; source = e))?;
    migrate(&write).await?;
    let read = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts.read_only(true))
        .await
        .map_err(|e| pf_err!(HOST_DB_OPEN, "readers"; source = e))?;
    Ok(HostDb { read, write })
}

async fn migrate(pool: &SqlitePool) -> Result<(), PfError> {
    let m = |e: sqlx::Error| pf_err!(HOST_DB_MIGRATE, "host migrations"; source = e);
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS pf_migrations (module TEXT NOT NULL, version INTEGER NOT NULL,
           name TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, PRIMARY KEY (module, version))",
    )
    .execute(pool)
    .await
    .map_err(m)?;
    let applied: Option<i64> =
        sqlx::query_scalar("SELECT MAX(version) FROM pf_migrations WHERE module = 'host'")
            .fetch_one(pool)
            .await
            .map_err(m)?;
    let known = MIGRATIONS.iter().map(|x| x.0).max().unwrap_or(0);
    if applied.is_some_and(|a| a > known) {
        return Err(pf_err!(
            HOST_DB_NEWER,
            "host database is newer than this binary ({applied:?} > {known})"
        ));
    }
    for (version, name, sql) in MIGRATIONS {
        if applied.is_some_and(|a| a >= *version) {
            continue;
        }
        let mut tx = pool.begin().await.map_err(m)?;
        sqlx::raw_sql(sql).execute(&mut *tx).await.map_err(m)?;
        sqlx::query("INSERT INTO pf_migrations (module, version, name) VALUES ('host', ?, ?)")
            .bind(version)
            .bind(name)
            .execute(&mut *tx)
            .await
            .map_err(m)?;
        tx.commit().await.map_err(m)?;
    }
    Ok(())
}

/// Shorthand for mapping query errors at a call site that has no better code.
pub fn q(what: &'static str) -> impl Fn(sqlx::Error) -> PfError {
    move |e| pf_err!(HOST_DB_QUERY, "{what}"; source = e)
}
