//! Typed module settings stored in the module database (ARCH 6.4). The declared
//! [`SettingSpec`]s drive the generic settings form, validation and defaults.
use std::sync::Arc;

use serde::{Serialize, de::DeserializeOwned};

use crate::{
    Clock, Db, EventBus, PfError,
    codes::*,
    pf_err,
    wire::{SettingKind, SettingSpec},
};

#[derive(Clone)]
pub struct Settings {
    module_id: Arc<str>,
    db: Db,
    specs: Arc<Vec<SettingSpec>>,
    bus: EventBus,
    clock: Clock,
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("module_id", &self.module_id)
            .finish_non_exhaustive()
    }
}

impl Settings {
    pub fn new(
        module_id: Arc<str>,
        db: Db,
        specs: Vec<SettingSpec>,
        bus: EventBus,
        clock: Clock,
    ) -> Self {
        Self {
            module_id,
            db,
            specs: Arc::new(specs),
            bus,
            clock,
        }
    }

    pub fn specs(&self) -> &[SettingSpec] {
        &self.specs
    }

    fn spec(&self, key: &str) -> Result<&SettingSpec, PfError> {
        self.specs
            .iter()
            .find(|s| s.key == key)
            .ok_or_else(|| pf_err!(SDK_CFG_SETTING_UNKNOWN, "no setting {key}"; key = key))
    }

    /// The raw JSON value: stored, or the declared default.
    pub async fn get_value(&self, key: &str) -> Result<serde_json::Value, PfError> {
        let spec = self.spec(key)?;
        let row: Option<String> =
            sqlx::query_scalar("SELECT value_json FROM pf_settings WHERE module = ? AND key = ?")
                .bind(&*self.module_id)
                .bind(key)
                .fetch_optional(&self.db.read)
                .await
                .map_err(|e| pf_err!(SDK_DB_SETTINGS_READ, "read {key}"; source = e))?;
        Ok(match row {
            Some(s) => serde_json::from_str(&s).unwrap_or_else(|_| spec.default.clone()),
            None => spec.default.clone(),
        })
    }

    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<T, PfError> {
        let v = self.get_value(key).await?;
        serde_json::from_value(v)
            .map_err(|e| pf_err!(SDK_DB_SETTINGS_DECODE, "decode {key}"; source = e))
    }

    /// Every declared setting with its current value.
    pub async fn all(&self) -> Result<serde_json::Map<String, serde_json::Value>, PfError> {
        let mut out = serde_json::Map::new();
        for s in self.specs.iter() {
            out.insert(s.key.clone(), self.get_value(&s.key).await?);
        }
        Ok(out)
    }

    /// Validate and store. Publishes `<module>.settings` with `{ key }`.
    pub async fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<(), PfError> {
        let spec = self.spec(key)?;
        let v = serde_json::to_value(value).unwrap_or(serde_json::Value::Null);
        validate(spec, &v)
            .map_err(|msg| pf_err!(SDK_CFG_SETTING_INVALID, "{key}: {msg}"; key = key))?;
        sqlx::query(
            "INSERT INTO pf_settings (module, key, value_json, updated_at) VALUES (?, ?, ?, ?)
             ON CONFLICT (module, key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        )
        .bind(&*self.module_id)
        .bind(key)
        .bind(v.to_string())
        .bind(self.clock.now_ms())
        .execute(&self.db.write)
        .await
        .map_err(|e| pf_err!(SDK_DB_SETTINGS_WRITE, "write {key}"; source = e))?;
        self.bus.publish(
            &format!("{}.settings", self.module_id),
            &serde_json::json!({ "key": key }),
        );
        Ok(())
    }
}

/// Pure check of a value against its spec. Returns a short reason on failure.
pub fn validate(spec: &SettingSpec, v: &serde_json::Value) -> Result<(), String> {
    match &spec.kind {
        SettingKind::Bool => v
            .is_boolean()
            .then_some(())
            .ok_or_else(|| "expected true or false".into()),
        SettingKind::Int { min, max } => match v.as_i64() {
            Some(n) if n >= *min && n <= *max => Ok(()),
            Some(n) => Err(format!("{n} is outside {min} to {max}")),
            None => Err("expected a whole number".into()),
        },
        SettingKind::Duration => match v.as_i64() {
            Some(n) if n >= 0 => Ok(()),
            _ => Err("expected a duration in milliseconds".into()),
        },
        SettingKind::Text | SettingKind::Path => v
            .is_string()
            .then_some(())
            .ok_or_else(|| "expected text".into()),
        SettingKind::Select { options } => match v.as_str() {
            Some(s) if options.iter().any(|o| o.value == s) => Ok(()),
            _ => Err("not one of the options".into()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::SelectOption;
    use serde_json::json;

    fn spec(kind: SettingKind) -> SettingSpec {
        SettingSpec {
            key: "k".into(),
            label: "K".into(),
            help: String::new(),
            kind,
            default: json!(null),
            admin_only: false,
        }
    }

    #[test]
    fn validation_per_kind() {
        assert!(validate(&spec(SettingKind::Bool), &json!(true)).is_ok());
        assert!(validate(&spec(SettingKind::Bool), &json!(1)).is_err());
        let int = spec(SettingKind::Int { min: 1, max: 10 });
        assert!(validate(&int, &json!(5)).is_ok());
        assert!(validate(&int, &json!(11)).is_err());
        assert!(validate(&int, &json!("5")).is_err());
        let sel = spec(SettingKind::Select {
            options: vec![SelectOption {
                value: "a".into(),
                label: "A".into(),
            }],
        });
        assert!(validate(&sel, &json!("a")).is_ok());
        assert!(validate(&sel, &json!("b")).is_err());
        assert!(validate(&spec(SettingKind::Duration), &json!(-1)).is_err());
    }
}
