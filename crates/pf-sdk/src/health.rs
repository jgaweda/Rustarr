//! Health reporting (ARCH 6.6). Components report ok, degraded or down; a change is pushed to
//! the host, which aggregates it into the manifest and the nav status dots.
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    Clock,
    host::SharedHost,
    wire::{HealthComponent, HealthReport, HealthStatus},
};

#[derive(Clone)]
pub struct Health {
    components: Arc<Mutex<BTreeMap<String, HealthComponent>>>,
    host: SharedHost,
    clock: Clock,
}

impl std::fmt::Debug for Health {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Health")
            .field("report", &self.current())
            .finish()
    }
}

impl Health {
    pub fn new(host: SharedHost, clock: Clock) -> Self {
        Self {
            components: Arc::default(),
            host,
            clock,
        }
    }

    /// Record a component's status. Pushes to the host only when status or message changed.
    pub async fn report(&self, component: &str, status: HealthStatus, message: &str) {
        let changed = {
            let mut map = self.components.lock().unwrap_or_else(|p| p.into_inner());
            let same = map
                .get(component)
                .is_some_and(|c| c.status == status && c.message == message);
            if !same {
                map.insert(
                    component.to_owned(),
                    HealthComponent {
                        component: component.to_owned(),
                        status,
                        message: message.to_owned(),
                        at: self.clock.now_ms(),
                    },
                );
            }
            !same
        };
        if changed {
            if status != HealthStatus::Ok {
                tracing::warn!(component, ?status, message, "health changed");
            } else {
                tracing::info!(component, "health ok");
            }
            if let Err(e) = self.host.health(&self.current()).await {
                e.log();
            }
        }
    }

    pub fn report_snapshot(&self) -> HealthReport {
        self.current()
    }

    fn current(&self) -> HealthReport {
        let map = self.components.lock().unwrap_or_else(|p| p.into_inner());
        HealthReport::from_components(map.values().cloned().collect())
    }
}
