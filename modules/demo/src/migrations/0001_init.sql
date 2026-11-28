-- Forward only. Never edit a released migration; add 0002_*.sql instead (ARCH 20.5:
-- expand and contract). Tables start with the module id in snake case.
CREATE TABLE demo_samples (
  id INTEGER PRIMARY KEY,
  at INTEGER NOT NULL -- Unix ms, UTC
);
CREATE INDEX demo_samples_at ON demo_samples (at DESC);
