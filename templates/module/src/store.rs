//! SQL for this module's own tables (prefix `{{snake}}_`). Runtime queries only; writes go
//! through `db.write`, reads through `db.read` (ARCH 5).
use pf_sdk::{Db, PfError, pf_err};

use crate::codes::*;

pub async fn record(db: &Db, at_ms: i64) -> Result<(), PfError> {
    pf_sdk::sqlx::query("INSERT INTO {{snake}}_samples (at) VALUES (?)")
        .bind(at_ms)
        .execute(&db.write)
        .await
        .map_err(|e| pf_err!({{CONST}}_DB_RECORD, "insert sample"; source = e))?;
    Ok(())
}

/// Newest first. Backed by the index on `at` (every list query has a matching index).
pub async fn recent(db: &Db, limit: i64) -> Result<Vec<i64>, PfError> {
    pf_sdk::sqlx::query_scalar("SELECT at FROM {{snake}}_samples ORDER BY at DESC LIMIT ?")
        .bind(limit)
        .fetch_all(&db.read)
        .await
        .map_err(|e| pf_err!({{CONST}}_DB_RECENT, "select recent"; source = e))
}

pub async fn count(db: &Db) -> Result<i64, PfError> {
    pf_sdk::sqlx::query_scalar("SELECT COUNT(*) FROM {{snake}}_samples")
        .fetch_one(&db.read)
        .await
        .map_err(|e| pf_err!({{CONST}}_DB_COUNT, "count"; source = e))
}

/// Returns how many rows were removed.
pub async fn reset(db: &Db) -> Result<u64, PfError> {
    pf_sdk::sqlx::query("DELETE FROM {{snake}}_samples")
        .execute(&db.write)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| pf_err!({{CONST}}_DB_RESET, "delete"; source = e))
}
