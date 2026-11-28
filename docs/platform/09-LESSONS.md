# 09. Lessons from the prior app

What the first project taught, and where this plan applies each lesson. Sources are
The prior app's own documents (`docs/strategy/IMPROVEMENTS.md`, `docs/architecture/BOUNDARIES.md`,
`docs/architecture/WORKER.md`, `design-assets/NAVIGATION.md`, `docs/design/SIMPLIFICATION.md`,
`design-assets/motion-plan.md`, `docs/qa/REGRESSION_PLAYBOOK.md`) and its repository as of
`2a89ae9`: about 240,000 lines of TypeScript and Svelte, roughly 100 server domains and 987
test files in one application.

## 1. Structure

| What happened                                                                                                                              | What this plan does                                                                                              |
| ------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------- |
| One application grew to about 100 domains. Boundaries were added afterwards as a lint with a baseline of existing violations.              | Boundaries are physical: a module is its own crate, binary, database and web bundle. The host cannot import one. |
| Modules could be switched off, but their code, tables and routes were still shipped and loaded.                                            | A module that is not enabled is not installed.                                                                   |
| Heavy background work stalled page loads until it was moved, late and partially, into a second worker process.                             | Every module is its own process from the first day.                                                              |
| Thirteen tables carried `movie_id` and `series_id` pairs, and 173 places branched on movie versus TV. Each new media kind multiplied this. | Views depend on capabilities, not media kinds. A new kind is a new provider.                                     |
| Each table was defined in several places and parallel branches claimed the same migration number.                                          | Each module owns its database and its migrations. There is no shared schema to collide on.                       |
| Migrations ran even when the pre-update backup failed, and an older image would boot against a newer schema.                               | Snapshot before every update, refuse a newer schema, expand and contract migrations, tested rollback.            |
| Viewer access was a hand-written allow list; a new route was silently admin-only until someone remembered.                                 | Role is declared per route and nav entry; every mutating route needs a viewer-refused test.                      |

## 2. Performance

| What happened                                                                                             | What this plan does                                                                             |
| --------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| A dashboard tab held four event streams; two tabs hit the browser's connection limit.                     | One multiplexed event stream per tab, owned by the shell.                                       |
| Section switches waited for the server before anything changed on screen (0.4 to 1.7 s under throttling). | Selection changes on the next frame; pages render from a client cache keyed by event revisions. |
| No reliable change signal existed, so a client cache could not be trusted.                                | The event hub provides one; collectors publish only on change.                                  |
| Snapshotting a large grid for a view transition delayed content by 0.3 to 0.7 s.                          | Heavy pages are excluded from view transitions and use the skeleton layer.                      |
| Small UI additions during navigation each cost about 100 ms under CPU throttling.                         | Budgets are measured in CI under throttling, per navigation.                                    |
| List payloads were megabytes until fields the list never read were dropped.                               | Snapshot endpoints return what the view needs; long lists are virtualized and paged.            |
| Builds and type checks needed an 8 GB heap.                                                               | Small crates and per-module web packages build and test alone.                                  |

## 3. Design and motion

| What happened                                                                                        | What this plan does                                                                               |
| ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Motion became coherent only once it was reduced to two gestures and three rules (the platform).      | The same two gestures and rules are the base; a spatial grammar ties movement to the nav level.   |
| Settings sprawled to about 150 routes and needed two simplification passes and an ownership map.     | Settings are generated from each module's declared schema; one owner per setting by construction. |
| A third-party component kit set the look.                                                            | An own component library on tokens, with a gallery and visual regression tests.                   |
| Contrast, fonts and reduced motion were protected by tests, and those tests caught real regressions. | Those tests are carried over and extended.                                                        |

## 4. Process and quality

| What happened                                                                                                | What this plan does                                                                           |
| ------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| A single local gate (`verify.sh`) and a rule to push only to `dev`, with promotion after green CI, worked.   | `just verify`, the same branch flow, plus staging, channels and a promotion checklist.        |
| Tests that depended on the environment (root user, network, real services) failed outside CI.                | Tests are hermetic: fake clock, fixtures, mock upstreams, temp directories. No live services. |
| Plans written for agents worked when they were task by task, with acceptance commands and "locate" steps.    | The task list has the same shape, with acceptance per task.                                   |
| Parity documents (subtitles, migration) kept ports honest.                                                   | Parity tables and exported test vectors for every port; differential tests.                   |
| Verifying a file's real properties (for example Atmos from the stream, not the release name) avoided errors. | Decisions about media use probed facts, never names. Verification gates before any replace.   |
| Features touching files grew their own move, delete and repair code paths.                                   | One crate is the only code allowed to write under a library root.                             |
| Problems were hard to trace across a large process.                                                          | One error code per failure site and one request id across processes.                          |

## 5. What to take from the code, and what to leave

Take, as behaviour evidence and test vectors: release parsing and scoring, quality and custom
formats, naming, indexer definitions and their engine's behaviour, subtitle scoring and
naming, probe parsing, conversion planning and estimates, the audio shortfall rules, the
arr migration parity checks, the session and transcode normalisation for playback.

Take, as design assets: the type scale and motion tokens, the motion mock, the skeleton and
progress timing rules, the contrast and font tests.

Leave: the server framework and its routing, the single shared database schema, the
headless-browser and captcha code, the in-process module switches, the worker bridge, the
settings pages, the component kit, and anything written to work around those.
