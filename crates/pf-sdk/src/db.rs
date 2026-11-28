//! The module database (ARCH 5): one SQLite file per module, WAL, one writer connection and
//! four readers. Ported from `reference/sdk_proto` (`open_db`, `run_migrations`), plus the
//! refusal of a database written by a newer module version (ARCH 4.5).
use std::{path::Path, str::FromStr, time::Duration};

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

use crate::{PfError, codes::*, pf_err};

/// A forward-only migration. `version` starts at 1 and is never reused.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// `write` has exactly one connection; every write goes through it. `read` is read-only.
#[derive(Clone, Debug)]
pub struct Db {
    pub read: SqlitePool,
    pub write: SqlitePool,
}

/// The owner name under which the SDK's own tables are migrated in every module database.
pub const SDK_MIGRATION_OWNER: &str = "_sdk";

/// Tables the SDK owns in every module database. More arrive with secrets, connections,
/// jobs and metrics (tasks P0.11 to P0.13): append, never edit.
pub static SDK_MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "settings",
    sql: "CREATE TABLE pf_settings (module TEXT NOT NULL, key TEXT NOT NULL, value_json TEXT NOT NULL,
            updated_at INTEGER NOT NULL, PRIMARY KEY (module, key)) WITHOUT ROWID;",
}];

pub async fn open_db(path: &Path) -> Result<Db, PfError> {
    let url = format!("sqlite://{}", path.display());
    let opts = SqliteConnectOptions::from_str(&url)
        .map_err(|e| pf_err!(SDK_DB_OPEN, "bad path {}", path.display(); source = e))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(Duration::from_secs(5));
    let write = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(opts.clone())
        .await
        .map_err(|e| pf_err!(SDK_DB_OPEN, "open writer {}", path.display(); source = e))?;
    let read = SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(opts.read_only(true))
        .await
        .map_err(|e| pf_err!(SDK_DB_OPEN, "open readers {}", path.display(); source = e))?;
    Ok(Db { read, write })
}

/// Apply pending migrations for `owner` in order, each in its own transaction. Refuses a
/// database that already has a version this binary does not know (written by a newer one).
pub async fn run_migrations(
    pool: &SqlitePool,
    owner: &str,
    migs: &[Migration],
) -> Result<(), PfError> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS pf_migrations (module TEXT NOT NULL, version INTEGER NOT NULL,
           name TEXT NOT NULL, applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
           PRIMARY KEY (module, version))",
    )
    .execute(pool)
    .await
    .map_err(|e| pf_err!(SDK_DB_MIGRATE, "create pf_migrations"; source = e))?;

    let newest_known = migs.iter().map(|m| m.version).max().unwrap_or(0);
    let newest_applied: Option<i64> =
        sqlx::query_scalar("SELECT MAX(version) FROM pf_migrations WHERE module = ?")
            .bind(owner)
            .fetch_one(pool)
            .await
            .map_err(|e| pf_err!(SDK_DB_MIGRATE, "read versions for {owner}"; source = e))?;
    if let Some(applied) = newest_applied
        && applied > newest_known
    {
        return Err(pf_err!(SDK_DB_NEWER,
            "{owner} database is at version {applied}, this build knows up to {newest_known}";
            owner = owner, applied = applied, known = newest_known));
    }

    for m in migs {
        let done: Option<i64> = sqlx::query_scalar(
            "SELECT version FROM pf_migrations WHERE module = ? AND version = ?",
        )
        .bind(owner)
        .bind(m.version)
        .fetch_optional(pool)
        .await
        .map_err(|e| pf_err!(SDK_DB_MIGRATE, "check {owner} v{}", m.version; source = e))?;
        if done.is_some() {
            continue;
        }
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| pf_err!(SDK_DB_MIGRATE, "begin {owner} v{}", m.version; source = e))?;
        sqlx::raw_sql(m.sql).execute(&mut *tx).await.map_err(
            |e| pf_err!(SDK_DB_MIGRATE, "apply {owner} v{} {}", m.version, m.name; source = e),
        )?;
        sqlx::query("INSERT INTO pf_migrations (module, version, name) VALUES (?, ?, ?)")
            .bind(owner)
            .bind(m.version)
            .bind(m.name)
            .execute(&mut *tx)
            .await
            .map_err(|e| pf_err!(SDK_DB_MIGRATE, "record {owner} v{}", m.version; source = e))?;
        tx.commit()
            .await
            .map_err(|e| pf_err!(SDK_DB_MIGRATE, "commit {owner} v{}", m.version; source = e))?;
        tracing::info!(
            owner,
            version = m.version,
            name = m.name,
            "migration applied"
        );
    }
    Ok(())
}

/// Open the database and apply the SDK's migrations, then the module's.
pub async fn open_module_db(
    path: &Path,
    module_id: &str,
    migs: &[Migration],
) -> Result<Db, PfError> {
    let db = open_db(path).await?;
    run_migrations(&db.write, SDK_MIGRATION_OWNER, SDK_MIGRATIONS).await?;
    run_migrations(&db.write, module_id, migs).await?;
    Ok(db)
}

#[cfg(test)]
mod tests {
    use super::*;

    static V1: &[Migration] = &[Migration {
        version: 1,
        name: "init",
        sql: "CREATE TABLE t_a (id INTEGER PRIMARY KEY);",
    }];
    static V2: &[Migration] = &[
        Migration {
            version: 1,
            name: "init",
            sql: "CREATE TABLE t_a (id INTEGER PRIMARY KEY);",
        },
        Migration {
            version: 2,
            name: "more",
            sql: "CREATE TABLE t_b (id INTEGER PRIMARY KEY);",
        },
    ];

    #[tokio::test]
    async fn migrations_run_once_and_newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.db");
        open_module_db(&path, "t", V2).await.unwrap();
        // Running again is a no-op.
        let db = open_module_db(&path, "t", V2).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pf_migrations WHERE module = 't'")
            .fetch_one(&db.read)
            .await
            .unwrap();
        assert_eq!(n, 2);
        db.write.close().await;
        db.read.close().await;
        // An older binary (knows only v1) refuses the v2 database.
        let err = open_module_db(&path, "t", V1).await.unwrap_err();
        assert_eq!(err.code(), "SDK-DB-003");
    }

    #[tokio::test]
    async fn readers_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        let db = open_module_db(&dir.path().join("m.db"), "t", V1)
            .await
            .unwrap();
        assert!(
            sqlx::query("INSERT INTO t_a (id) VALUES (1)")
                .execute(&db.read)
                .await
                .is_err()
        );
        sqlx::query("INSERT INTO t_a (id) VALUES (1)")
            .execute(&db.write)
            .await
            .unwrap();
    }
}
