//! SQL for `dashboard_layouts`. Runtime queries only; writes go through `db.write`, reads
//! through `db.read` (ARCH 5). Lookups are by primary key, so no extra index is needed.
use pf_sdk::{Db, PfError, pf_err};

use crate::{codes::*, model::LayoutItem};

/// The stored item list for `user_id`, or `None` when the user has never saved one.
/// A row that does not decode is reported as `DASHBOARD-DB-004`.
pub async fn load(db: &Db, user_id: i64) -> Result<Option<Vec<LayoutItem>>, PfError> {
    let row: Option<String> =
        pf_sdk::sqlx::query_scalar("SELECT layout_json FROM dashboard_layouts WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&db.read)
            .await
            .map_err(
                |e| pf_err!(DASHBOARD_DB_READ, "select layout"; user_id = user_id; source = e),
            )?;
    row.map(|json| {
        serde_json::from_str(&json).map_err(
            |e| pf_err!(DASHBOARD_DB_DECODE, "decode layout"; user_id = user_id; source = e),
        )
    })
    .transpose()
}

pub async fn save(db: &Db, user_id: i64, items: &[LayoutItem], now_ms: i64) -> Result<(), PfError> {
    let json = serde_json::to_string(items).map_err(
        |e| pf_err!(DASHBOARD_DB_ENCODE, "encode layout"; user_id = user_id; source = e),
    )?;
    pf_sdk::sqlx::query(
        "INSERT INTO dashboard_layouts (user_id, layout_json, updated_at) VALUES (?, ?, ?)
         ON CONFLICT (user_id) DO UPDATE SET layout_json = excluded.layout_json, updated_at = excluded.updated_at",
    )
    .bind(user_id)
    .bind(json)
    .bind(now_ms)
    .execute(&db.write)
    .await
    .map_err(|e| pf_err!(DASHBOARD_DB_WRITE, "upsert layout"; user_id = user_id; source = e))?;
    Ok(())
}

/// Returns true when a row was removed.
pub async fn delete(db: &Db, user_id: i64) -> Result<bool, PfError> {
    pf_sdk::sqlx::query("DELETE FROM dashboard_layouts WHERE user_id = ?")
        .bind(user_id)
        .execute(&db.write)
        .await
        .map(|r| r.rows_affected() > 0)
        .map_err(|e| pf_err!(DASHBOARD_DB_DELETE, "delete layout"; user_id = user_id; source = e))
}
