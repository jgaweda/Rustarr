-- Forward only. Never edit a released migration; add 0002_*.sql instead (ARCH 20.5:
-- expand and contract). Tables start with the module id in snake case.
CREATE TABLE {{snake}}_samples (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL -- Unix ms, UTC
);
CREATE INDEX {{snake}}_samples_at ON {{snake}}_samples (at DESC);
