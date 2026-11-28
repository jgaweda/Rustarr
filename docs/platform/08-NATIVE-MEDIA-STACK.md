# 08. Native media stack: rewriting the arr feature sets in Rust

Decision (owner, 2026-11-28): integrate with the running Sonarr, Radarr, Lidarr and Whisparr
first (`03-MODULES.md` M7 and M10), then rewrite each feature set as a native Rust module and
retire the C# applications one feature at a time. The move from development to production
must be smooth. This file is that plan. Read `01-ARCHITECTURE.md` sections 18 to 20 first.

Two facts make this tractable:

- The views depend on capabilities (`media.queue`, `media.calendar`, `media.wanted`, and so
  on), not on Sonarr or Radarr. A native provider of the same capability needs no UI change.
- The prior app already contains a working TypeScript implementation of most of this, with tests
  and fixtures. The work is a rewrite of known logic into Rust, not an invention.

## 1. What is ported from the prior app

Sizes are non-test TypeScript lines at the prior app `2a89ae9`, to show relative weight.

| The prior app domain (`src/lib/server/`)                                                                                      | Lines  | Test files | Becomes                                                                                   |
| ----------------------------------------------------------------------------------------------------------------------------- | ------ | ---------- | ----------------------------------------------------------------------------------------- |
| `indexers` (definitions engine, Newznab, Torznab, auth, rate limits, status) plus `data/indexers/definitions` (41 YAML files) | 33,500 | 37         | crates `pf-indexer-dsl`, `pf-newznab`; pack `indexers`                                    |
| `scoring`, `quality`, `filters`                                                                                               | 13,000 | 34         | crates `pf-release-parser`, `pf-quality`, `pf-scoring`; pack `profiles`                   |
| `monitoring`, `acquisition`, `releases`, `blocklist`                                                                          | 11,600 | 18         | packs `monitor`, `grabber`, `blocklist`                                                   |
| `downloads`, `downloadClients` (tracking, import pipeline, categories, extraction)                                            | 36,500 | 69         | pack `download-tracker`, `importer`; the `dl-*` adapters gain the send and remove actions |
| `library`, naming (`src/lib/naming`), `metadata`                                                                              | 39,000 | 68         | crates `pf-naming`, `pf-media-model`; packs `movies`, `tv`, `renamer`, `meta-tmdb`        |
| `music`                                                                                                                       | 10,100 | 18         | pack `library-music`, `meta-musicbrainz`                                                  |
| `migration` (import from Sonarr and Radarr, parity checks, ledger)                                                            | 7,400  | 11         | pack `arr-migrate`                                                                        |
| `automation`, `smartlists`, `library-lists`, `requests`, `calendar`                                                           | 13,000 | 10         | packs `lists`, `requests`, `calendar-feed`; later                                         |
| `arr` (Sonarr and Radarr compatible API)                                                                                      | 4,000  | 11         | pack `arr-compat-api` (lets tools that speak the arr API talk to the native stack)        |

Not ported: the headless browser and captcha code, Live TV, streaming gateway, ROMs. They
are separate decisions.

**Porting method (the language rule applies: rewrite, do not wrap).**

1. For each TypeScript unit, first export its test vectors: a one-time script in the
   the prior app repository runs the existing function over its fixtures and a large corpus (for
   the parser: every release title in the owner's arr history and in the fixtures) and writes
   `fixtures/native/<unit>/*.json` (input and expected output). The JSON is committed. The
   script is not part of the platform and nothing in the platform runs TypeScript.
2. Write the Rust unit as a pure function in a library crate.
3. A differential test runs the Rust function over the exported vectors. The port is done
   when it matches, with every intentional difference listed in the crate's `PARITY.md`.
4. Port the TypeScript unit tests as Rust tests as well; they document intent.
5. Property tests and fuzzing for every parser (`06-IMPROVEMENTS.md` section 5).

## 2. Target structure

### 2.1 Pure library crates (no IO, compiled into the packs that need them)

| Crate               | Contents                                                                                                                                                                                                         |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pf-media-model`    | Shared types: movie, series, season, episode, artist, album, track, release, quality, language, ids (TMDB, TVDB, IMDb, MusicBrainz).                                                                             |
| `pf-release-parser` | Release title to structured fields: title, year, season and episode forms (including daily, absolute, multi-episode, packs), source, resolution, codec, audio, HDR, group, edition, proper and repack, language. |
| `pf-quality`        | Quality definitions, ordering, size limits, upgrade and cutoff logic.                                                                                                                                            |
| `pf-scoring`        | Custom formats (conditions, matching), profile scoring, release comparison, rejection reasons. Includes the verified Atmos rules (`docs/audio/ATMOS.md`).                                                        |
| `pf-naming`         | Naming tokens and templates, folder and file names, illegal character handling, the rename preview calculation.                                                                                                  |
| `pf-indexer-dsl`    | The definition engine: load a YAML definition, build requests, parse HTML, JSON and XML responses with selectors and filters, login flows.                                                                       |
| `pf-newznab`        | Newznab and Torznab clients, capabilities, categories.                                                                                                                                                           |
| `pf-decision`       | The decision engine as pure functions: given an item, its profile, its current file, candidates and history, return accept or reject with reasons, and the pick.                                                 |
| `pf-import-plan`    | Import planning as pure functions: given a completed download's file list and the wanted items, return the mapping, target paths, and whether to hard link, copy or move.                                        |

### 2.2 Packs

| Pack                                                                                       | Kind               | Provides                                                           | Consumes                                                             |
| ------------------------------------------------------------------------------------------ | ------------------ | ------------------------------------------------------------------ | -------------------------------------------------------------------- |
| `media-registry`                                                                           | service            | `media.ownership` (who owns each item), id mapping                 |                                                                      |
| `meta-tmdb`, `meta-tvdb`, `meta-musicbrainz`                                               | service, on demand | `media.metadata`                                                   |                                                                      |
| `profiles`                                                                                 | service            | `media.profiles` (quality profiles, custom formats)                |                                                                      |
| `indexers`                                                                                 | service            | `release.search`, `indexer.stats`                                  |                                                                      |
| `movies`, `tv`, `music` (the same modules, with the source switched from remote to native) | service            | `media.library`, `media.calendar`, `media.wanted`, `media.catalog` | `media.metadata`, `media.profiles`, `media.ownership`                |
| `monitor`                                                                                  | service            | search scheduling (RSS sync, missing, cutoff unmet)                | `media.wanted`, `release.search`, `media.profiles`                   |
| `grabber`                                                                                  | service            | `media.queue`, `media.history`                                     | `download.client`, `media.profiles`, `media.ownership`, `blocklist`  |
| `blocklist`                                                                                | service            | `blocklist`                                                        |                                                                      |
| `download-tracker`                                                                         | service            | completed-download events                                          | `download.client`                                                    |
| `importer`                                                                                 | service            | import events                                                      | `media.library`, `media.ownership`; writes through `pf-media-safety` |
| `renamer`                                                                                  | service            | rename preview and apply                                           | `media.library`; writes through `pf-media-safety`                    |
| `arr-migrate`                                                                              | service            | import from Sonarr, Radarr, Lidarr                                 | the starr modules' connections, native providers                     |
| `arr-compat-api`                                                                           | service            | a Sonarr and Radarr compatible HTTP API                            | native providers                                                     |

The Movies, TV Shows, Music and Books modules (`03-MODULES.md` M7) keep their menu (Library,
Activity, Wanted, Settings), their data and their settings when the native source replaces the
remote one. Only the source changes, and the Settings view gains sections as native packs arrive
(profiles and custom formats, indexer management, download clients, naming, import lists) through
the `settings.section` capability. New views arrive only where a feature has no home yet (manual
search with rejection reasons, manual import, rename preview).

## 3. The transition model

### 3.1 One owner per item

An item (a movie, a series, an artist) is managed by exactly one system at any time: a
remote arr instance or the native stack. `media-registry` holds that fact
(`item id, kind, owner, since, handover journal`). Every native pack that can act (search,
grab, import, rename, delete) asks `media.ownership` first and does nothing for an item it
does not own. the `movies`, `tv`, `music` and `books` modules mark remote-owned items as such. This single rule is what prevents
two systems grabbing or importing the same thing.

Second barrier: the native stack uses its own download client categories (for example
`platform-movies`), never the arr applications' categories, so neither side ever sees the
other's downloads.

### 3.2 Maturity stages per feature set

Each native pack that replaces an arr function moves through stages. The stage is a setting
of the module that owns the source (for example Movies, Settings, Source), changed only by the
owner, and shown there with the evidence for its gate.

| Stage     | What the native pack does                                                                                                                       | What the arr application does       | Gate to enter the next stage                                                                                                                                                   |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 0 Off     | Not enabled.                                                                                                                                    | Everything.                         | Pack passes its tests and the differential vectors.                                                                                                                            |
| 1 Shadow  | Runs on real inputs and records what it **would** do. No side effects (the staging guard of ARCH 20.2 applies to this pack even in production). | Everything.                         | Agreement with the arr application's actual behaviour at or above the feature's threshold (3.3) over 14 days and a minimum sample; every disagreement reviewed and classified. |
| 2 Canary  | Owns a small, explicit set of items (chosen by the owner: a tag, a root folder, or a list), and acts for them. Staged rollout rules apply.      | Everything else.                    | 30 days, at least 50 completed cycles (search to import) for owned items, zero safety violations, zero manual repairs needed.                                                  |
| 3 Primary | Owns everything of its kind. New items are added natively.                                                                                      | Standby: installed, not monitoring. | 30 days with no fallback to the standby.                                                                                                                                       |
| 4 Retired | The same.                                                                                                                                       | Removed. The connection is deleted. | The owner removes the arr container.                                                                                                                                           |

Moving back a stage is always possible and is one action: ownership returns to the arr
application (items are monitored there again), the native pack drops to Shadow, and nothing
is deleted on either side.

### 3.3 Shadow comparisons (what "agreement" means, per feature)

Shadow mode compares native decisions with what the arr application really did, using data
the arr API already exposes. Each comparison is a small job that writes rows to
`<pack>_shadow (at, subject, native_json, arr_json, verdict, reason)` and a daily report.

| Feature                    | Native computes                                               | Compared with (from the arr API)                                                                                                 | Threshold                                                        |
| -------------------------- | ------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- |
| Release parser             | Parsed fields for every title seen                            | The `parse` endpoint's result for the same title, and parsed fields stored in history                                            | 99.5%                                                            |
| Quality and custom formats | Quality, matched formats and score for each release           | The quality and custom format score the arr application recorded for the same release                                            | 99%                                                              |
| Decision                   | Accept or reject with reasons, and the pick among candidates  | For each grab in history: the candidate list from an interactive search, the release that was grabbed, and the rejection reasons | 97% same pick; 100% of native picks acceptable under the profile |
| Indexer search             | Results from the native indexer engine for the same query     | Results the arr application or Prowlarr got (count, titles, sizes, links)                                                        | 98% overlap                                                      |
| Wanted, calendar           | Missing, cutoff unmet and upcoming lists                      | The arr application's lists                                                                                                      | 100%                                                             |
| Import plan                | File to item mapping and target paths for a finished download | The paths in the history's import events for that download                                                                       | 99.5%                                                            |
| Rename                     | Rename preview for every file                                 | The arr application's rename preview                                                                                             | 100% (differences listed and accepted one by one)                |
| Queue tracking             | Status of each tracked download                               | The arr queue's status for the same download                                                                                     | 99%                                                              |

Thresholds are starting values. A disagreement is classified as native wrong (a bug to fix),
arr wrong (recorded, with the reason), or intended difference (added to the crate's
`PARITY.md`). Only "native wrong" counts against the threshold after review.

### 3.4 Migrating data (pack `arr-migrate`)

Ported from the prior app's `migration` domain, which already has parity checks, a ledger and
fixtures.

- Reads from the arr API: root folders, quality definitions and profiles, custom formats,
  tags, items with their monitored state and files, history, blocklist, naming settings,
  indexers and download clients (the latter two as proposals, since secrets are not returned).
- Always starts as a preview: a report of what will be created, what maps to what, and what
  cannot be mapped, with counts. Nothing is written until the owner applies it.
- Idempotent and resumable: a ledger maps every arr id to a native id; running it again
  updates rather than duplicates.
- Does not touch media files. Native libraries adopt the files where they are, after
  verifying each with `pf-mediainfo`.
- Reversible until Primary: the migrated native records can be dropped and the ledger
  cleared without affecting the arr application.

### 3.5 Handover of an item (canary and primary)

A journaled, reversible procedure in `media-registry`:

1. Check the native record exists, its files are verified, and no download for the item is
   active on either side (wait, or refuse).
2. Journal `begin`. Set the item unmonitored in the arr application through its API.
3. Set the owner to native. Enable native monitoring for it.
4. Journal `done`. Publish `media.ownership.changed`.

Recovery on start completes or reverses an interrupted handover so that exactly one side
monitors the item. Reversal is the same steps in the other direction. Bulk handover runs the
procedure per item with a progress view and stops on the first failure.

### 3.6 Import and rename safety

The importer and renamer write to libraries, so `05-CONVERT.md` section 1 applies through
`pf-media-safety`: confinement, journal, no overwrite without the trash, verification before
anything is removed. Additional rules for imports:

- A file from a torrent client that is still seeding is hard linked into the library when
  source and destination are on one filesystem, else copied and verified. The source is
  never moved or deleted while the client still tracks it.
- An upgrade (a better file replacing an existing one) is a `replace`: the old file goes to
  the trash and can be restored.
- A file is imported only after `pf-mediainfo` confirms it is what the release claimed
  (resolution, audio, runtime within tolerance of the metadata, not a sample, not an archive
  left unextracted). Mismatches go to a manual import queue with the reason.
- Staged rollout (dry run, canary, limited, automatic) applies per library, as for flows.

## 4. Build order

Each step is one or more packs that are useful on their own and can be at a different
maturity stage. Steps N1 to N3 produce no behaviour change in production: they run in Shadow.

| Step | Packs and crates                                                                                            | Becomes useful as                                                                                                                        | Depends on            |
| ---- | ----------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- | --------------------- |
| N0   | `media-registry`, `pf-media-model`, shadow framework in the SDK, staging environment and channels (ARCH 20) | The safety net for everything after                                                                                                      | Phase 0, Phase 4      |
| N1   | `pf-release-parser`, `pf-quality`, `pf-scoring`, `pf-naming`; pack `profiles`                               | A profiles and custom formats editor; parser and scoring shadowing the arr applications; `arr-migrate` preview                           | N0                    |
| N2   | `pf-indexer-dsl`, `pf-newznab`; pack `indexers`                                                             | Native indexer management and manual search (`release.search`), which also unlocks donor search for `audio-tracks`; can replace Prowlarr | N1                    |
| N3   | `meta-*`, `movies`, `tv`; `arr-migrate` apply                                                               | Native library records mirroring the arr applications (read-only), native calendar and wanted in Shadow                                  | N1                    |
| N4   | `pf-decision`; packs `monitor`, `grabber`, `blocklist`, `download-tracker`                                  | Decision shadowing; then Canary: native search and grab for owned items                                                                  | N2, N3                |
| N5   | `pf-import-plan`; packs `importer`, `renamer`                                                               | Import plan and rename shadowing; then Canary: the full cycle for owned items                                                            | N4, `pf-media-safety` |
| N6   | Primary for movies, then for TV                                                                             | Radarr, then Sonarr, on standby and later retired                                                                                        | N5 at Canary gates    |
| N7   | `library-music`, `meta-musicbrainz`                                                                         | Lidarr replaced by the same path                                                                                                         | N5                    |
| N8   | `arr-compat-api`, `lists`, `requests`, `calendar-feed`                                                      | Other tools keep working against the native stack; the remaining convenience features                                                    | N6                    |
| N9   | Private library natively (the `private` module's own copies of N3 to N5 logic through the shared crates)    | Whisparr replaced, inside the locked space                                                                                               | N6                    |

Movies go first at every stage: one file per item makes every comparison and every handover
simpler than episodes and season packs.

## 5. Tasks

Task ids continue in `04-TASKS.md` as Phase 7. Each pack follows the standard module
definition of done plus the three below.

| Task  | Work                                                                                                                                                                                                                                                                                                                | Accept                                                                                                                                                                                                   |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| P7.0  | ARCH section 20: `PF_ENV`, the staging guard in `pf-http` and `pf-media-safety`, channels in the catalog and module manager, snapshots and rollback with the N-1 compatibility test, `xtask promote`, the promotion checklist page, kill switches, configuration export and import, the staging container template. | A staging instance restored from a production snapshot cannot write to a library or send a non-GET upstream request (tests for both barriers); promote and roll back work end to end with the demo pack. |
| P7.1  | Shadow framework in the SDK: a `shadow` table helper, comparison job scaffold, daily report, the stage setting and its gate evidence page. `media-registry` with ownership, id mapping, journaled handover and recovery.                                                                                            | Crash injection on handover leaves exactly one owner; a pack at Shadow produces no side effect (traced).                                                                                                 |
| P7.2  | Vector export scripts in the prior app repository for parser, quality, scoring, naming, decision and import planning; committed vectors.                                                                                                                                                                            | Vectors exist with counts recorded; a README states the prior app commit they came from.                                                                                                                 |
| P7.3  | `pf-media-model`, `pf-release-parser`, `pf-quality`, `pf-scoring`, `pf-naming`.                                                                                                                                                                                                                                     | Differential tests pass; `PARITY.md` per crate lists every intended difference; fuzz targets run clean for one hour each.                                                                                |
| P7.4  | Pack `profiles` with its editor views; parser and scoring shadow jobs against the starr modules.                                                                                                                                                                                                                    | Shadow reports appear for a fixture arr instance; thresholds computed correctly on seeded data.                                                                                                          |
| P7.5  | `pf-indexer-dsl` (port the engine and all 41 definitions), `pf-newznab`, pack `indexers`, manual search view, indexer shadow comparison.                                                                                                                                                                            | Every definition parses its recorded response fixtures; rate limits and login flows tested.                                                                                                              |
| P7.6  | `meta-tmdb`, `meta-tvdb`; `movies`, `tv`; `arr-migrate` (preview, apply, ledger, reverse).                                                                                                                                                                                                                          | Migration from fixture Sonarr and Radarr instances is idempotent and reversible; calendar and wanted match the fixtures.                                                                                 |
| P7.7  | `pf-decision`; `monitor`, `grabber`, `blocklist`, `download-tracker`; decision shadow job; Canary controls.                                                                                                                                                                                                         | Differential tests; a canary item is searched, grabbed with the native category, tracked; a remote-owned item is never touched (test).                                                                   |
| P7.8  | `pf-import-plan`; `importer`, `renamer`, manual import view, rename preview view; shadow jobs.                                                                                                                                                                                                                      | Every rule in section 3.6 has a test; crash and fault injection through `pf-media-safety`; a seeding source is never moved.                                                                              |
| P7.9  | Stage progression on the owner's server: Shadow reviews, Canary for movies then TV, Primary, standby, retirement. This task is operational and paced by the gates, not by coding.                                                                                                                                   | Each gate's evidence page is green and the owner has made each stage change.                                                                                                                             |
| P7.10 | `library-music`, `meta-musicbrainz`, then N8 and N9.                                                                                                                                                                                                                                                                | As above, per pack.                                                                                                                                                                                      |

Additional definition of done for a native pack:

- [ ] Its pure logic matches the exported vectors, and intended differences are documented.
- [ ] It has a Shadow comparison with a threshold, and acts on nothing it does not own.
- [ ] Its stage can be lowered in one action with no data loss on either side.
