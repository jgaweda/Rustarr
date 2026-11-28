# 00. Start here: handoff to the implementing agent

You are picking up a finished plan and writing the implementation. This file tells you what
you are building, what is settled, what is proven, what is not, and exactly how to begin.
Read it fully before anything else.

## 1. The job in one paragraph

Build **the platform** (it has no product name yet): a modular front door to the owner's Unraid server. A
small Rust host with no feature code; every feature is a separately installed module that
exists on the machine only while enabled; a Svelte shell with a top-tier, motion-rich design.
Near-term features: server and Unraid dashboards, playback and download analytics, arr
integration, flow-based file processing under a strict media safety contract, subtitles and
audio tracks, a private space, and temporary file sharing. Later: the arr feature sets
rewritten natively in Rust.

## 2. Start from scratch

Decision D17 (README): **this is a new project in a new repository, written from scratch.**
The prior app is not converted, migrated or wrapped. It is a source of:

- lessons (`09-LESSONS.md`), which are already built into this plan;
- behaviour evidence: its tests and fixtures show what correct output looks like, and for
  some pure logic (release parsing, scoring, naming, subtitle handling, probe parsing) they
  are used as exported test vectors;
- design assets: tokens, the motion system, `design-assets/motion-mock.html`.

Wherever this plan says "port", read "rewrite in Rust, using the TypeScript logic and tests as
a guide where that is faster than designing fresh". If a cleaner design is evident, use it and
keep the old tests only as evidence of intended behaviour. Never carry over structure,
naming or workarounds just because they exist.

## 3. Reading order

| Order | File                                                | Read                               | Why                                                        |
| ----- | --------------------------------------------------- | ---------------------------------- | ---------------------------------------------------------- |
| 1     | this file                                           | all                                | orientation                                                |
| 2     | `README.md`                                         | all                                | scope, the 17 decisions, the executor rules                |
| 3     | `01-ARCHITECTURE.md`                                | all                                | the backbone you build first                               |
| 4     | `04-TASKS.md`                                       | Phase map, Phase 0, Phase 1        | what to do, in order                                       |
| 5     | `reference/*`                                       | the three prototypes, and run them | working code to start from                                 |
| 6     | `02-FRONTEND.md`                                    | before Phase 1                     | shell, design, motion                                      |
| 7     | `03-MODULES.md`                                     | the section for the module in hand | per-module specification                                   |
| 8     | `05-CONVERT.md`                                     | before Phase 5                     | flows and the media safety contract                        |
| 9     | `08-NATIVE-MEDIA-STACK.md`                          | before Phase 7                     | native rewrite and stage gates                             |
| 10    | `09-LESSONS.md`                                     | once                               | why the plan is shaped this way                            |
| 11    | `06-IMPROVEMENTS.md`                                | when a phase is done               | what could come next; not committed scope                  |
| -     | `reference-private/` (stays outside the repository) | only for Phase 5                   | private reference material, never copied in (decision D16) |

Do not load everything into one session. Load this file, the README, and the files the
current task names.

## 4. What is proven and what is not

Treat these differently. Proven things are starting points. Unproven things get a spike or
an early test before anything is built on them.

**Proven (compiled and tested, Rust 1.97; code in `reference/`):**

| Prototype      | Proves                                                                                                    |
| -------------- | --------------------------------------------------------------------------------------------------------- |
| `host_proto`   | Install on enable, run as a child process, proxy over a Unix socket, remove on disable, checksum refusal. |
| `sdk_proto`    | Module trait core, per-module migrations, two-pool SQLite, event bus, SSE, cancel-token tasks.            |
| `errors_proto` | One error code per failure site, function captured at compile time, code chains.                          |

**Verified facts:** the reference product's documentation (all pages) and a first running-copy
capture covering 150 of its 264 elements (the rest are built from documentation, by the
owner's decision; no further access is needed); Whisparr version 3 item and lookup routes; Stash query names and filter fields.

**Specified but not proven. Do the listed check first:**

| Item                                                                    | First check                                                       | Task       |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------- | ---------- |
| Loading a module's separately built Svelte bundle into the shell        | The module-loading spike; stop and report if it fails             | P1.1       |
| Static (musl) module binaries with sqlx, reqwest, bollard               | Build the demo module and one real module statically in CI        | P0.4       |
| Pack signing, catalog, update and rollback                              | Tests in the pack and module manager tasks                        | P0.5, P0.7 |
| Unraid GraphQL schema and behaviour                                     | Capture from the owner's server; synthetic fixtures until then    | P2.6       |
| Every upstream response shape (Plex, download clients, arr, Whisparr)   | Captures; mark synthetic fixtures                                 | per module |
| Colour token values meeting contrast                                    | The contrast test; adjust lightness only                          | P1.2       |
| Hard links and atomic renames on Unraid user shares                     | The per-root capability test, verified on the owner's server      | P5.3       |
| The JavaScript engine running real flow scripts                         | A corpus of scripts in the engine's test suite                    | P5.11      |
| Rust crates named as candidates (inference, OCR, images, archives, PDF) | Confirm maintained, pure Rust, licence compatible before adopting | per pack   |
| All thresholds and budgets (performance, quality floors, shadow gates)  | They are starting values; record measurements and tune            | ongoing    |

## 5. Before the first line of code

The owner needs to provide these. Ask once, clearly. Defaults are given where work can start
without an answer.

| Need                                                                                                                                             | Default if not answered yet                                             |
| ------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------- |
| A new, empty, private repository for the product, attached to your session                                                                       | None: you cannot start without it. Do not create one yourself.          |
| The plan export (`plan/`, `design-assets/`, `reference-private/`) read-only, and the prior app's source read-only for the ports in Phases 5 to 7 | Phases 0 to 4 need only the export                                      |
| The product name                                                                                                                                 | Keep "the platform" and the `pf` prefix; the rename is isolated (P0.15) |
| A CI secret `PF_BRAND_DENYLIST` (terms from `reference-private/07-REFERENCE-PARITY.md` section 8)                                                | Brand check fails closed; ask before the first push                     |
| A signing key pair for packs (public key compiled in, private key as a CI secret)                                                                | Generate a development key; `PF_ALLOW_UNSIGNED=1` in dev only           |
| Access for captures (a machine on the LAN attached to the session, or exported files)                                                            | Synthetic fixtures, listed in `fixtures/NEEDS_CAPTURE.md`               |
| Unraid version and a read-only API key                                                                                                           | Build against the published schema; mark fixtures synthetic             |

## 6. The path

Task ids are in `04-TASKS.md` (and `08-NATIVE-MEDIA-STACK.md` for Phase 7). Phases were
written at different times; **this is the order to execute them in.**

| Milestone | Tasks                                                   | The owner gets                                                                                                                   |
| --------- | ------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| M0        | P0.1 to P0.17 (do P0.16, error codes, right after P0.3) | A host that installs and removes a demo module; CI, image, brand check                                                           |
| M1        | P1.1 (spike) to P1.9                                    | The shell: navigation, design system, motion, module manager                                                                     |
| M2        | P2.1 to P2.10, then P7.0                                | **First install on the server**: system, Docker, Unraid, dashboard, launcher; staging instance, channels, promotion and rollback |
| M3        | P2B.1 to P2B.3                                          | Temporary file sharing                                                                                                           |
| M4        | P3.1 to P3.7, P4.1 to P4.4                              | Playback and download analytics; arr integration                                                                                 |
| M5        | P4B.1 to P4B.4                                          | The private space                                                                                                                |
| M6        | P5.0 to P5.10                                           | Flows: safety core, engine, core elements, editor                                                                                |
| M7        | P5B.1 to P5B.6                                          | Subtitles and audio tracks                                                                                                       |
| M8        | P5.11 to P5.13, P6.1 to P6.8                            | Remaining flow packs, parity sign-off, hardening, release 1.0                                                                    |
| M9        | P7.1 to P7.10                                           | Native media stack, stage by stage                                                                                               |

Rules of the road:

- M0 and M1 are strictly ordered. After M1, modules are independent: M3, M4, M5 and the
  safety tasks P5.1 to P5.5 can run in parallel by separate agents, one module each.
- From M2 on, nothing reaches the owner's production server except through staging and the
  promotion checklist (ARCH section 20).
- Each milestone ends with: `just verify` green, `docs/STATUS.md` updated (what is built,
  what is verified live, what is fixture-only), and a short report to the owner.

## 7. Your first session

If this repository was seeded by the owner, `docs/platform/` and `docs/design-assets/` already
exist: skip the copy in step 2, and keep `reference-private/` outside the repository as before.

1. Confirm the product repository is attached. If not, ask the owner and stop.
2. Copy the export's `plan/` into the product repository as `docs/platform/` (it includes
   `reference/`, the three prototypes) and `design-assets/` as `docs/design-assets/`.
   **Do not copy `reference-private/` into the product repository.** Leave it where it is and
   read it only in Phase 5. The prior app's history is never copied. Paths in the plan such as
   `src/lib/styles/tokens.css` name files in the prior app; the design ones you need are in
   `design-assets/`.
3. Run the three prototypes' tests (`cargo test` in each `reference/*`). All must pass. If
   one fails on your toolchain, fix the prototype first and note what changed.
4. Do P0.1 (workspace skeleton) and P0.2 (tooling, including `brand-check` and `boundaries`).
5. Do P0.3 (`pf-sdk` wire types and contract), then P0.16's macro half (error codes) so
   everything after uses coded errors.
6. Continue with P0.4 onward, one task, one commit.
7. At the end of the session, write `docs/STATUS.md`: tasks done, tests added, anything that
   diverged from the plan and why, and the next task.

## 8. When the plan and reality disagree

The plan was written without building most of it. It will be wrong in places.

- **A detail is wrong but the intent is clear** (a signature, a crate API, a field name):
  fix it, note it in the commit body and in `docs/STATUS.md`. Do not stop.
- **A decision in README section 2 would have to change:** stop and ask the owner. These
  were the owner's choices: Rust only, not installed unless enabled, a feature set is a
  module, coded errors, media safety over everything, parity of capability, no reference
  branding, staged promotion, start from scratch.
- **A safety rule cannot be met for some case:** the case is skipped with a reason. Never
  weaken the rule.
- **Something is underspecified:** choose the simplest design that satisfies the decisions,
  write it into the relevant plan file in the same commit, and carry on.
- **An upstream API contradicts the plan:** the upstream is right. Update the plan file and
  the fixtures.

Keep the plan true: when the implementation settles a question, edit the plan file so the
next agent reads what is, not what was guessed.

## 9. Quality bar

The definition of done at the end of `04-TASKS.md` applies to every module. The points that
are most often skipped, and must not be:

- Pure logic separated from IO and tested without IO.
- One error code per failure site, each with a test that produces it.
- Every mutating route: admin only, audited, with a test that a viewer is refused.
- Nothing of a module on disk before it is enabled; nothing but its data after it is disabled.
- Every page handles loading, empty, error, stale and ready, works with reduced motion, the
  keyboard, a phone width and both themes.
- No test skipped, weakened or deleted to get a green run.

## 10. Kickoff prompt

The owner gives you your instructions in the message that starts your session. If you are
reading this file without them, ask the owner for the repository and export locations
(section 5) before doing anything else.
