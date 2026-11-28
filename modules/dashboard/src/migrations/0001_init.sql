-- Forward only. Never edit a released migration; add 0002_*.sql instead (ARCH 20.5:
-- expand and contract). Tables start with the module id in snake case.
--
-- One row per user. `layout_json` is the full ordered item list, including items whose
-- widget is currently unavailable (module disabled), so they come back on re-enable.
CREATE TABLE dashboard_layouts (
  user_id INTEGER PRIMARY KEY,
  layout_json TEXT NOT NULL,
  updated_at INTEGER NOT NULL -- Unix ms, UTC
);
