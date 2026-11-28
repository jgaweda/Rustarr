# 05. The `convert` module: flow-based file processing

This file replaces section M8 of `03-MODULES.md`. Goal: feature parity with the reference product, built
on a media safety contract that is stricter than the reference product's own. Read `01-ARCHITECTURE.md`
first. Module id `convert`, nav label "Flows", space Tools.

**Parity is a requirement, not an aim (README decision D12).** The inventory in section 8 is
the floor. Task P5.0 audits it against the reference product's documentation and a running copy, adds
whatever is missing, and the phase is not done until `reference-private/PARITY.md` shows every the reference product
capability as matched, deliberately different (`reference-private/07-REFERENCE-PARITY.md` section 5), or explicitly declined by the
owner. Work clean-room: match behaviour from documentation, the user interface, exported flow
files and element lists. Do not copy the reference product source code or text. The safety contract
(decision D13) wins wherever it conflicts with parity.

**Packs.** This area ships as the `convert` service (safety core, engine, libraries, video
elements) plus the optional packs in `03-MODULES.md`, "Pack decomposition": element packs
that provide `flow.elements`, `convert-scripts`, `convert-reports`, `convert-workers` and
`tool-*` packs. An element pack receives a working file inside the run's work directory and
returns an output number and a new working file. It is never given a library path and cannot
reach `safety`.

**Source status.** The parity baseline is verified: all 478 pages of the reference product
documentation were read and inventoried in `reference-private/07-REFERENCE-PARITY.md` and `reference-private/` (264 flow
elements, 23 plugins, the whole platform). Where this file and that inventory disagree on
what the reference product does, the inventory is right. What documentation could not settle is listed
there for task P5.0, which checks a running copy.

The prior app conversion code (`src/lib/server/conversion/`, `docs/library/CONVERSION.md`,
`docs/strategy/CONVERSION_PLAN.md`) remains the reference for probe parsing, planning,
estimates and encoder detection. Port its tests and fixtures.

## 1. Media safety contract

**No mistakes are allowed when touching media.** Every rule below is an invariant with at
least one named test (`safety_s<n>_...`). The safety core (sections 1.1 to 1.4) is built and
tested before any element that encodes, and nothing outside it may delete, move or overwrite
a library file. If a rule cannot be met for a file, the file is skipped with a reason. When
in doubt, do nothing.

The safety core lives in the library crate `pf-media-safety` (ARCH 18.5) so that every module
that writes to a library (`convert`, `subtitles`) uses the same code and the same tests. The
gates that need media knowledge (1.2, 1.3, 1.6) stay in `convert`.

### 1.1 Invariants

| #   | Invariant                                                                                                                                                                                                    |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| S1  | An original file's bytes are never modified. All output is written to a new file.                                                                                                                            |
| S2  | Only one code path (`safety::replace`) can remove an original from its library path, and only after every verification gate in 1.3 has passed for that exact output file.                                    |
| S3  | Replacing never deletes. The original goes to the library's trash folder and stays for `trash_days` (default 30). Restore is one action and is itself verified.                                              |
| S4  | At every instant, at least one complete, verified copy of the content exists at a library path or in the trash. There is no moment with neither.                                                             |
| S5  | Every step of a replace is written to a write-ahead journal before it is taken and marked after it completes. On start, recovery brings every interrupted replace to a consistent state without human input. |
| S6  | A file is only eligible when all pre-flight gates in 1.2 pass at the moment the run starts, and the source is checked again for changes immediately before replace.                                          |
| S7  | Lossy operations never run without explicit approval: per run for manual runs, and through the staged rollout in 1.5 for automated flows.                                                                    |
| S8  | The policy guards in 1.6 are enforced in the planner. No flow, script or setting can produce a plan that violates one without the specific named override, which is recorded in the run log.                 |
| S9  | The first verification failure in an automated flow pauses that flow for its library and raises a notification. It does not continue to the next file.                                                       |
| S10 | Every run keeps a complete record: the plan, the exact argument vector, ffmpeg's full stderr, the verification report, checksums, and each journal step.                                                     |
| S11 | Paths are confined. A canonicalized path must be inside a configured library root or the module's work directory. Symbolic links are never followed out of a root. Nothing is ever executed through a shell. |
| S12 | The module never writes to a library root it has not been granted explicitly, and a root can be marked read-only (analysis and reports only).                                                                |

### 1.2 Pre-flight gates (all must pass before a run starts)

| Gate                | Check                                                                                                                                                                                                  |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Stable              | Size and mtime unchanged for the library's hold time (default 10 minutes). A file still being written is never touched.                                                                                |
| Fresh probe         | The stored probe matches the file's current size and mtime, else re-probe.                                                                                                                             |
| Source integrity    | The source decodes without errors (`ffmpeg -v error -xerror -i <src> -map 0 -f null -`, sampled by default, full when the flow asks). A damaged source is marked "Source damaged" and never converted. |
| Not in use          | Not currently playing (the `plex.sessions` topic, when the plex module is installed, lists playing file paths). Not locked by another run.                                                             |
| Not mid-download    | Not inside a path a download client reports as incomplete (the `downloads.queue` topic, when installed).                                                                                               |
| Hard links          | `st_nlink > 1` means another path shares the data (usually a seeding torrent). Default: skip with reason "hard linked". Converting would double disk use and gain nothing for the seed.                |
| Free space          | Free space on the work filesystem and on the destination filesystem each exceed 1.2 times the estimate, and stay above the library's `min_free` after the run.                                         |
| Permissions         | The file and its directory are writable by the module user. Owner, group, mode and extended attributes are captured for reapplication.                                                                 |
| Path                | Invariant S11.                                                                                                                                                                                         |
| Run window and load | Inside the library's schedule; system load and temperature below the configured ceilings (from `system.stats`, when installed).                                                                        |

### 1.3 Verification gates (all must pass before replace)

| Gate             | Check                                                                                                                                                                                                                                       |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Parses           | ffprobe reads the output and reports the expected container.                                                                                                                                                                                |
| Stream inventory | The output's streams match the plan exactly: count per type, codec, language, channel layout, default and forced flags, titles, attachments, chapters count.                                                                                |
| Duration         | Container duration and each kept stream's duration are within max(0.5 s, 0.1%) of the source.                                                                                                                                               |
| Frame count      | When the frame rate is not changed, the video frame count is within 0.1% of the source.                                                                                                                                                     |
| Full decode      | `ffmpeg -v error -xerror -i <out> -map 0 -f null -` exits 0 with empty stderr. The whole file, not a sample. This is the default and can be relaxed to sampled only for lossless remux presets.                                             |
| Sync             | The start time offset between the first video and each audio stream differs from the source by at most 40 ms.                                                                                                                               |
| Colour and HDR   | Colour primaries, transfer, matrix, range, bit depth, chroma format, mastering display and content light metadata equal the source, unless the plan declares the change. Dolby Vision and HDR10+ presence equal the source unless declared. |
| Quality (lossy)  | VMAF on sampled segments (default 6 segments of 10 s, spread evenly) meets the flow's floor (default mean 93, minimum segment 88). The floors are settings; the defaults are a starting point to be tuned on the owner's library.           |
| Size sanity      | Output is larger than 1% of the source. For presets whose purpose is saving space, output is smaller than the source, else the result is "kept original" and the output is discarded.                                                       |
| Source unchanged | Source size, mtime and a hash of its first and last 16 MB equal the values recorded at pre-flight.                                                                                                                                          |
| Output durable   | The output and its directory are fsynced. Its SHA-256 is recorded. After a cross-filesystem copy the hash is recomputed from the destination.                                                                                               |

### 1.4 The replace algorithm (`safety::replace`)

Work files may live on a fast work disk. The last step always happens on the destination
filesystem.

1. Journal `begin` with source path, output path, final path, hashes.
2. If the output is on another filesystem: copy it to `<dest dir>/.<name>.pf-tmp`, fsync,
   re-hash, compare (journal `staged`).
3. Put the original in the trash: `<root>/.pf-trash/<yyyy-mm-dd>/<relative path>`. Try a hard
   link first (instant, same filesystem), fall back to copy plus hash compare (journal
   `trashed`). The original is still at its library path at this point.
4. `rename(staged, final)`. When `final` equals the original path this atomically replaces it.
   When the extension changed, rename to the new path and then unlink the old path (journal
   `swapped`).
5. Reapply owner, group, mode and extended attributes. Apply the mtime policy (default: keep
   the original mtime). Rename sidecar files that share the old base name when the name
   changed (`.srt`, `.nfo`, `-thumb.jpg` and similar).
6. fsync the directory. Journal `done`. Publish `convert.replaced` with old path, new path
   and a summary, so other modules can rescan (the arr and plex modules subscribe).

Recovery on start, for each journal entry not `done`: before `trashed`, delete the staged
file and mark `aborted`; after `trashed` and before `swapped`, verify the trash copy by hash
and either finish the swap (staged file present and its hash matches) or remove the trash
copy and mark `aborted`; after `swapped`, finish step 5 and 6.

Unraid note, unverified and listed in `docs/STATUS.md` for live testing: on a user share
(`/mnt/user/...`) hard links and renames only stay on one physical disk when both paths are on
that disk. When a library root is added, the module tests whether a hard link and an atomic
rename work between the root and its trash folder and records the result. Where they do not,
it uses the copy and hash path and says so in the library settings.

### 1.5 Staged rollout for automated flows

A flow attached to a library moves through four stages. Each stage change is an admin action.

| Stage     | Behaviour                                                                                                                                                                   |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Dry run   | The flow runs up to the first writing element for every file and records what it would do: plan, estimate, policy decisions. Nothing is written. Produces a report.         |
| Canary    | The first 5 files (setting) run to completion but stop before replace. The admin reviews each in the compare view (stills, metrics, stream tables) and approves or rejects. |
| Limited   | Automatic, with a daily cap on files and bytes, during the run window only.                                                                                                 |
| Automatic | No cap. Invariant S9 still applies.                                                                                                                                         |

Editing a flow in a way that changes any writing element resets it to Canary.

### 1.6 Policy guards (enforced in the planner)

| Guard                                                                                                                                                   | Override                                |
| ------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------- |
| Never upscale resolution or raise frame rate.                                                                                                           | none                                    |
| Never re-encode video to the same codec or a less efficient one (HEVC to H.264) to "save space".                                                        | `allow_codec_downgrade`                 |
| Skip video re-encode when the source bitrate is already under the per-resolution floor (defaults: 2160p 12 Mbps, 1080p 4 Mbps, 720p 2 Mbps, SD 1 Mbps). | change the floors                       |
| Never re-encode lossless or object audio (TrueHD, TrueHD Atmos, DTS-HD MA, DTS:X, FLAC, PCM). Copy it. Additive presets add a track next to it.         | `allow_lossless_audio_loss`             |
| Never remove a track unless the flow names it. Always keep at least one audio track and never remove the only track in the original language.           | none                                    |
| Never drop forced subtitles or change which subtitle is forced or default unless the flow says so.                                                      | named in the flow                       |
| Dolby Vision or HDR10+ dynamic metadata would be lost: do nothing.                                                                                      | `allow_dv_loss`, `allow_hdr10plus_loss` |
| Keep bit depth and chroma format. A 10 bit source stays 10 bit. No silent 4:4:4 to 4:2:0.                                                               | named in the flow                       |
| Interlaced or telecined source: do nothing until the flow makes an explicit deinterlace or inverse telecine decision.                                   | named in the flow                       |
| Variable frame rate stays variable. Never force constant frame rate.                                                                                    | named in the flow                       |
| Embedded closed captions (in the video stream) are lost by re-encoding: flag, and do nothing unless they are extracted first.                           | `allow_cc_loss`                         |
| Container cannot hold a kept stream (for example PGS subtitles or TrueHD in MP4): do nothing, with the reason.                                          | none                                    |
| Never burn in subtitles unless the flow asks.                                                                                                           | named in the flow                       |

### 1.7 ffmpeg invocation rules

- Argument vectors through `tokio::process::Command`. Always `-nostdin -hide_banner -y` to a
  work path that the run created. Never a shell.
- Explicit `-map` for every stream that is kept. Never rely on ffmpeg's default stream
  selection, which silently drops streams.
- Every stream not targeted by the plan is copied (`-c copy` per stream).
- Preserve global metadata, chapters and attachments explicitly (`-map_metadata 0`,
  `-map_chapters 0`, attachments mapped) unless the plan removes them.
- Progress from `-progress pipe:1 -nostats`. Full stderr captured to the run log.
- Hardware encoders are used only after a runtime probe encodes a one second test clip
  successfully with that encoder on this machine. Software encoding is the fallback and the
  quality reference; the UI states that hardware encoders trade quality per bit for speed.
- The exact flag set for each operation is snapshot tested (`insta`). Any flag the executor
  is not certain about must be checked against the ffmpeg documentation for the bundled
  version, not guessed.

### 1.8 Required safety tests

- One or more `safety_s<n>_...` tests per invariant, per pre-flight gate, per verification
  gate and per policy guard.
- Crash injection: a test hook aborts the process at every journal step of `replace`; a
  restart must recover with the original or the verified output at the library path and the
  hashes matching. Run for same-filesystem and cross-filesystem cases.
- Fault injection: truncated output, output with a dropped stream, shifted audio, wrong
  colour tags, a source modified during the run, disk full at each write, permission denied.
  In every case the original is byte-identical afterwards (hash compared).
- Property tests (`proptest`): for arbitrary generated `MediaInfo` and flow configurations,
  the planner never emits a plan that breaks a policy guard, never maps zero audio streams,
  and never produces an argument vector without an explicit map for each kept stream.
- End to end with clips generated by `ffmpeg -f lavfi` (H.264 and HEVC, 8 and 10 bit, with
  two audio tracks, subtitles, chapters and an attachment): remux, add audio track, video
  re-encode, subtitle extraction, track removal, restore from trash. CI installs ffmpeg and
  fails if any of these tests were skipped.
- Mutation check: `cargo mutants` on `safety/` in CI; surviving mutants in the replace,
  journal and verify code fail the job.

## 2. Concepts

| Concept      | Meaning here                                                                                                                                           |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Library      | A watched folder with a flow, schedule, filters, hold time, priority and rollout stage.                                                                |
| Flow         | A directed graph of elements. A file enters at the input element and follows numbered outputs.                                                         |
| Element      | One step: a condition, a file operation, a builder step, an integration call.                                                                          |
| Builder      | An in-memory model of the output's streams that builder elements edit. One executor element turns it into a single ffmpeg run.                         |
| Sub flow     | A reusable flow with declared inputs and outputs, used as an element.                                                                                  |
| Failure flow | A flow that runs when another flow fails (notify, tag, move aside).                                                                                    |
| Script       | JavaScript run in a sandbox: flow scripts (an element), shared scripts (imported), system scripts (scheduled or node pre-execute), function templates. |
| Variable     | Global named values usable in any element field through `{name}` templates.                                                                            |
| Template     | A ready-made flow that can be instantiated and edited.                                                                                                 |
| Worker       | A process that executes runs. One is built in. Remote workers on other machines can be added.                                                          |
| Tool pack    | An optional download of an external tool that ARCH section 19.3 allows (a different ffmpeg build, the RAR tool) into the module's own directory.       |
| Run          | One file through one flow, as a kernel job with a full log.                                                                                            |

## 3. Flow engine

```rust
pub struct Flow { pub id: String, pub name: String, pub kind: FlowKind /* Standard | Sub | Failure */, pub revision: u32,
    pub nodes: Vec<Node>, pub edges: Vec<Edge>, pub inputs: Vec<FlowField>, pub outputs: Vec<String> }
pub struct Node { pub id: String, pub element: String /* "video.builder.encode" */, pub config: serde_json::Value,
    pub label: Option<String>, pub x: f32, pub y: f32 }
pub struct Edge { pub from: String, pub output: u8, pub to: String }

#[async_trait]
pub trait Element: Send + Sync {
    fn meta(&self) -> &'static ElementMeta;   // id, group, label, help, outputs, config fields, writes: bool
    async fn run(&self, ctx: &mut RunCtx, config: &serde_json::Value) -> anyhow::Result<Outcome>;
}
pub enum Outcome { Output(u8), Complete, Fail(String) }
```

- Execution starts at the single input node. An element returns an output number; the engine
  follows that edge. No edge on that output ends the flow successfully. `Fail` or an error
  ends it as failed and runs the failure flow.
- `RunCtx` holds: the original file (immutable facts), the working file (the current
  candidate, always inside the run's work directory until `Replace Original` or a move
  element hands it to `safety`), variables, cached `MediaInfo` for original and working file,
  the builder model, the run log, and the cancel signal.
- `ElementMeta.writes` marks elements that write to a library. Dry run stops before the first
  one. Only `safety` implements those writes.
- Guards: at most 500 element executions per run, a per-element timeout (default 0 for
  encodes, 5 minutes otherwise), cycle detection at save time with explicit loop elements
  only.
- Templating in any text field: `{file.Name}`, `{file.Orig.Extension}`, `{vi.Video.Codec}`,
  `{vi.Resolution}`, `{library.Name}`, global variables, with filters for case and padding.
  The variable catalogue is generated from the code and shown in the editor.
- Flow validation at save: one input, every node reachable, required fields set, sub flow
  inputs satisfied, a writing element exists if the flow is attached to a library, and a
  safety lint that explains any override in use.
- Every save creates a revision. Any revision can be viewed, compared and restored. Flows
  export and import as JSON. The product imports and exports only its own flow format. Converting a flow exported from
  the reference product is done by a private, offline developer tool (`reference-private/07-REFERENCE-PARITY.md`
  section 8), never by product code.

Scripts run in an embedded JavaScript engine written in Rust (`boa_engine`). If a community
script uses syntax or a built-in the engine lacks, the gap is fixed or shimmed in Rust; a
C-based engine is not an option (ARCH section 19). The sandbox has no
file system or network access of its own. It gets a `Flow` object (variables, working file,
logging, `Execute` of allow-listed tools, HTTP through `pf-http` to hosts the admin has
allowed) and has a time limit and a memory limit. A script cannot call `safety` directly; it
can only set the working file and return an output number.

## 4. Libraries and scanning

Settings per library: name, path (inside a granted root), enabled, flow, rollout stage,
priority, processing order (as found, oldest, newest, smallest, largest, random, alphabetical),
schedule (a weekly grid of allowed hours), hold time, scan interval, file system watcher on or
off, include and exclude filters (glob and regex on path), extensions, files or folders mode
(a folder is processed as one unit), top level only, skip hidden, minimum and maximum size,
fingerprinting (detect a file already processed by content hash even if it was renamed or
replaced), reprocess when a file changes (by mtime and size or by hash), maximum concurrent
runs for this library, daily caps, `min_free`, trash days, mtime policy, read-only.

File statuses: Unprocessed, On Hold, Out of Schedule, Queued, Processing, Processed,
Processed (kept original), Failed, Skipped (with a reason from section 1.2 or 1.6),
Awaiting Approval (canary), Disabled, Duplicate, Source Damaged, Missing, Flow Not Found,
Mapping Issue (a remote worker cannot see the path).

File actions: process now, reprocess, reprocess with another flow, skip, set status, move to
top, hold until a time, view log, compare, restore original, delete from the list.

Scanner: an incremental walk keyed by `(path, size, mtime)`, plus `inotify` where it works
(it does not on some network and FUSE mounts; the scan interval is the fallback and the
library page states which is active).

## 5. Workers

- The built-in worker runs inside the module process: `runners` (concurrent runs), schedule,
  work directory (prefer an SSD, never inside a library), priority, niceness and I/O class,
  maximum file size, allowed libraries, per-worker variables, a pre-execute system script
  (return non-zero to decline work, used for hardware checks), temperature and load ceilings.
- Remote workers (last task of the phase): a small binary `pf-convert-worker` that connects
  out to the module over HTTPS with a token, declares its tools and encoders, and has path
  mappings from the server's paths to its own. A file whose path it cannot map gets status
  Mapping Issue. All safety gates and the replace run on the server side against the shared
  storage path; a remote worker returns an output file and its hash and never touches a
  library path itself.

## 6. Data

Tables in the module database: `convert_roots`, `convert_libraries`, `convert_files` (as in
the previous specification plus `status`, `status_reason`, `fingerprint`, `library_id`,
`flow_id`, `hold_until`, `order_key`), `convert_flows`, `convert_flow_revisions`,
`convert_scripts`, `convert_variables`, `convert_runs` (plan, per-element timings, sizes,
outcome, verification report, log path), `convert_journal` (invariant S5), `convert_trash`
(original path, trash path, hash, expires), `convert_locks`, `convert_workers`,
`convert_tool_packs`, `convert_schedules` (system scripts), `convert_webhooks`.

Run logs are files under the module data directory, one per run, compressed after 7 days and
kept for a configurable time.

## 7. Pages (Tools, Flows)

| View      | Contents                                                                                                                                                                                        |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Overview  | Storage saved, files processed, queue length, current runs with real progress, success rate, codec and resolution distribution before and after, upcoming files, recent results, worker status. |
| Files     | Table with status tabs, filters (library, codec, resolution, HDR, audio, issue, size), multi-select actions, and a file sheet: streams, issues, history of runs, log, compare.                  |
| Flows     | List with kind, libraries using it, rollout stage, last result. The editor (below). Templates gallery. Import and export.                                                                       |
| Libraries | Cards with status counts, stage, schedule grid, next scan. Editor for all settings in section 4. The link and rename capability test result.                                                    |
| Scripts   | Flow, shared and system scripts with an editor, a test runner against a sample file.                                                                                                            |
| Workers   | Built-in and remote workers, their tools and encoders, schedule, current runs.                                                                                                                  |
| Reports   | Storage saved over time, by library, by flow; processing time; codec, container, resolution, audio and language breakdowns; failures by reason; hardware use. Export to CSV.                    |
| Trash     | Originals awaiting expiry, with size, expiry date, restore and "delete now" (admin, confirmation types the file name).                                                                          |

**Flow editor.** A canvas with pan, zoom, a minimap, a searchable element palette grouped as
in section 8, drag to connect numbered output ports, inline validation messages, a config
side panel generated from `ElementMeta` fields, undo and redo, copy and paste, comments, and a
"Test with file" mode that runs the flow as a dry run and highlights the path taken with each
element's log. Use `@xyflow/svelte` for the canvas (an approved dependency for this module's
web package only, lazy loaded). Keyboard access to every action; a list view of the flow as an
accessible alternative to the canvas.

**Compare view.** Before and after: stream tables side by side with differences highlighted,
size and bitrate, VMAF per sampled segment, and matched still frames with a slider. Used for
canary approval and available for every run while the original is in the trash.

Motion: the Beacon when a run completes; progress bars move only with real progress.

## 8. Parity inventory

The inventory is in `reference-private/07-REFERENCE-PARITY.md`: section 3 maps every the reference product plugin to a
The platform pack and tier, section 4 maps every platform area, section 5 lists the deliberate
differences, and section 6 lists four decisions that are the owner's. The element tables
with exact names, fields, option values and outputs are in `reference-private/reference-video.md`,
`reference-private/reference-basic.md` and `reference-private/reference-plugins.md`; the platform detail is in
`reference-private/reference-platform.md`.

Concepts from the inventory that sections 2 to 7 of this file must be read as including:

| Concept          | Where it lands                                                                                                                                                                                                                                                                                                    |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Output policy    | Section 4: a per-library output policy and the matching flow element, executed only by `pf-media-safety`. A flow attached to a library must end in it or in an explicit writing element.                                                                                                                          |
| Presets          | Section 2: form-based Video, Audio and Image presets as an alternative to a flow. A preset compiles to a flow and passes every gate in section 1.                                                                                                                                                                 |
| Runner costs     | Section 5: each worker has a runner budget and a cost per resolution class (SD, 720p, 1080p, 4K, undetermined), plus codec, resolution and size filters.                                                                                                                                                          |
| Builder model    | Section 3: match the documented model (stream lists with deleted, index, title, language, default and forced-change flags; filters and encoding parameters per stream; a force-encode flag; "no changes" skips execution). Hardware decoding is the Executor's choice; hardware encoding is the encode element's. |
| Optimized encode | Section 1.3 and `convert-assist`: the VMAF-driven search and its override variables. Our quality gate reuses the same measurement.                                                                                                                                                                                |
| Variables        | Section 3: exact names and casing from the inventories, both casings accepted where the documentation is inconsistent.                                                                                                                                                                                            |
| Manual add       | Section 4: add files or URLs by hand with custom variables.                                                                                                                                                                                                                                                       |
| Tags, Resources  | Section 6: tables `convert_tags`, `convert_resources`.                                                                                                                                                                                                                                                            |
| Inbound webhooks | Section 10: under a declared public prefix (ARCH 18.6) with authentication, allow list and rate limits.                                                                                                                                                                                                           |
| Statuses         | Section 4: the reference product's current statuses are Unprocessed, Processing, Processed, Processing Failed, On Hold, Out of Schedule, Disabled, Missing Library. Duplicate, Flow not Found, Mapping Issue and Reprocess by Flow were removed upstream and are not required.                                    |

## 9. Built-in templates

Remux to MKV. Remux to MP4 for streaming. Add a compatibility audio track (E-AC-3 5.1 or AAC
stereo next to lossless audio). HEVC space saver (software, quality first). AV1 space saver.
Hardware HEVC (speed first, clearly labelled). Clean tracks (keep chosen languages). Fix
metadata and flags. Extract subtitles to sidecar files. Normalize audio loudness. Audio
library to Opus or AAC. Image library to WebP or AVIF. Comic library to CBZ. Each template
documents what it changes, what it never changes, and which policy guards apply.

## 10. Endpoints, topics, metrics

Endpoints (all under `/api/m/convert`): CRUD for roots, libraries, flows (plus revisions,
validate, export, import, test), scripts (plus test), variables, workers, schedules, webhooks,
tool packs; `files` list and actions; `runs` list, detail, log stream, cancel, approve, reject,
compare data; `trash` list, restore, purge; `reports/*`; `capabilities` (tools, versions,
probed encoders); `elements` (the catalogue the editor renders from).

Topics: `convert.badge`, `convert.runs`, `convert.files`, `convert.replaced`,
`jobs.convert`. Metrics: `convert.saved_bytes`, `convert.files_ok`, `convert.files_failed`,
`convert.queue`, `convert.runtime_s`, `convert.verify_failures`.

Widgets: `convert.queue` (S, M), `convert.saved` (S), `convert.current` (M), `convert.approvals` (S).

Module permissions: `media_write`, `spawn_process`, `network` (metadata lookups, community
repository, notifications).
