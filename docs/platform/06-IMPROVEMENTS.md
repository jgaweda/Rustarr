# 06. Improvement ideas

Ideas beyond the committed scope, ranked. None of these is in `04-TASKS.md` unless a row says
so. Each is sized as S (days), M (a week or two) or L (more), and names where it would live.
"Value" is a judgement for a single-owner Unraid server, not measured.

## 1. Recommended next, after the committed phases

| #   | Idea                                                                                                                                                                                | Where                                       | Size | Why it ranks high                                                                                   |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------- | ---- | --------------------------------------------------------------------------------------------------- |
| 1   | **Alert rules.** User-defined rules on any metric or topic: threshold, duration, quiet hours, severity, channel. Replaces the per-module hard-coded alerts.                         | new module `alerts`                         | M    | Turns a dashboard into something that tells you before a problem, the main job of a server console. |
| 2   | **Outbound notification channels.** ntfy, Discord, Telegram, email, generic webhook, and web push to the installed PWA. One place, used by every module.                            | `notify-*` packs providing `notify.channel` | S    | Already half built (in-app notifications). Needed by alerts, convert and health.                    |
| 3   | **Capacity forecasting.** Linear and seasonal fit on array, pool and share usage: "cache full in 23 days". Same for library growth.                                                 | `unraid`, `system`                          | S    | Uses data already collected. High signal, low effort.                                               |
| 4   | **Disk health trends.** SMART attributes over time (reallocated, pending, CRC errors, power-on hours) with change alerts, not only the pass or fail flag.                           | `unraid` or new `smart`                     | M    | Failing disks announce themselves in trends weeks before the flag flips.                            |
| 5   | **Event annotations on every chart.** Parity checks, container restarts, conversions, module updates drawn as markers on time series, plus one incident timeline page.              | host, `@platform/ui`                        | S    | Makes "what changed at 02:10" answerable. The event hub already has the data.                       |
| 6   | **Container updates.** Detect newer image digests, show changelog links, update one or all with rollback to the previous image.                                                     | `docker`                                    | M    | Daily-use feature on Unraid. Needs the same care as conversions: explicit, audited, reversible.     |
| 7   | **Global search.** One box over modules: containers, shares, media titles, files, settings, logs. Each module exposes a search endpoint; the command palette calls them.            | host, SDK                                   | M    | The command palette is already there; this makes it the fastest path to anything.                   |
| 8   | **Backup and restore of the platform itself**, including module data, on a schedule to a share, with a tested restore. (Committed as P6.3; listed here because it should not slip.) | host                                        | S    | Analytics history cannot be recreated.                                                              |

## 2. Server and Unraid

| Idea                                                                                                                                          | Where              | Size |
| --------------------------------------------------------------------------------------------------------------------------------------------- | ------------------ | ---- |
| Power and cost: UPS watts over time times an electricity tariff, per day and month. Estimate per-container share from CPU time.               | `unraid`           | S    |
| Service uptime checks: HTTP, TCP and ping probes for every app in the launcher, with history and response time.                               | new `uptime`       | M    |
| Log viewer: container logs and the Unraid syslog with search, level filter, live tail and saved searches.                                     | `docker`, `unraid` | M    |
| Compose and stack view: group containers by compose project or a user label, start and stop as a group, dependency order.                     | `docker`           | M    |
| Network: interface history, speed test on a schedule, DNS and gateway checks. Optional adapters for Pi-hole, AdGuard, UniFi.                  | new `network`      | M    |
| VPN and tunnel status (WireGuard peers, Tailscale, Cloudflare tunnel).                                                                        | `network`          | S    |
| Mover and cache behaviour: when the mover ran, what it moved, cache fill pattern over the day.                                                | `unraid`           | S    |
| Appdata and flash backup status, last success, size trend.                                                                                    | new `backups`      | S    |
| GPU telemetry: utilization, memory, temperature, encode sessions, per process.                                                                | `system`           | S    |
| Guarded array and parity controls (start a parity check, pause, schedule). Excluded so far as destructive; add only with typed confirmations. | `unraid`           | M    |
| Multi-server: one the platform showing several hosts, each running a small agent built from the same collectors.                              | host, new agent    | L    |

## 3. Media

| Idea                                                                                                                                                                 | Where                          | Size |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------ | ---- |
| Library quality goal: percentage of the library meeting a target (resolution, HDR, audio), "closest to goal" lists, upgrade campaigns. Port from the prior app.      | `arr` plus `convert` probe     | M    |
| Space reclaim advisor: large files nobody has watched in N months, duplicates across libraries, files that would shrink most. Feeds a convert flow or an arr delete. | `convert`, `plex`, `arr`       | M    |
| Playback problem finder: files that always transcode and why, per device, with the convert template that would fix each.                                             | `plex` plus `convert`          | M    |
| Jellyfin and Emby collectors writing the same analytics tables. Tautulli history import.                                                                             | new `jellyfin`, `plex`         | M    |
| Requests: a simple request page for household users routed to arr instances, with approval.                                                                          | new `requests`                 | M    |
| Calendar feed: an iCal URL of upcoming releases. A weekly digest notification (added, watched, saved space).                                                         | `arr`, host                    | S    |
| Subtitle coverage: which items lack subtitles in chosen languages; Bazarr adapter.                                                                                   | `arr`                          | S    |
| Download health: per-indexer and per-tracker success and speed scoring, stalled torrent auto-actions, ratio goals.                                                   | `downloads`                    | M    |
| Unified "what is happening to this title": request, grab, download, import, conversion and plays on one timeline per item.                                           | cross-module events, host page | M    |
| Native media stack: port the prior app's parser, scoring, naming, then library and acquisition, replacing remote arr instances behind the same pages.                | new modules                    | L    |

## 4. Platform and experience

| Idea                                                                                                                                                                  | Where             | Size |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------- | ---- |
| Automations: reuse the convert flow engine for non-file triggers (an event, a schedule, a webhook) with actions from any module. "When a download finishes, then...". | new `automations` | L    |
| Passkeys and two-factor sign-in. OIDC single sign-on (Authelia, Authentik).                                                                                           | host              | M    |
| Per-space locks for any space, not only Private (the lock itself is committed as task P4B.2).                                                                         | host              | S    |
| Kiosk mode: a read-only, auto-rotating dashboard for a wall display, with burn-in-safe motion and no controls.                                                        | shell             | S    |
| Shared read-only dashboards by signed link with expiry.                                                                                                               | host              | S    |
| Multiple dashboards per user, with presets ("Server", "Media night", "Maintenance").                                                                                  | `dashboard`       | S    |
| Home Assistant: expose the platform metrics as sensors (MQTT discovery), and show Home Assistant entities as widgets.                                                 | new module        | M    |
| Public API tokens with scopes, outbound webhooks for every event topic, an OpenAPI description generated from the host and SDK routes.                                | host, SDK         | M    |
| Prometheus endpoint exporting every metric series, for people who also run Grafana.                                                                                   | host              | S    |
| Guided setup: detect running containers (Plex, SABnzbd, Sonarr) from Docker labels and ports, and offer to add them as connections.                                   | host, `docker`    | S    |
| Demo mode: run the whole app from fixtures with no server, for screenshots, development and trying modules before enabling them.                                      | `pf-dev`          | S    |
| Localization through Paraglide, starting with the strings files already kept per package.                                                                             | all               | M    |
| Theme editor: accent per space, density, a high-contrast theme, optional OLED black.                                                                                  | shell             | S    |
| Health score: one number per module and for the server, with the reasons, shown in the top bar.                                                                       | host              | S    |
| Config as files: export and import connections, layouts, flows and rules as one archive (secrets excluded), to rebuild a server quickly.                              | host              | S    |

## 5. Engineering quality

| Idea                                                                                                                                                      | Size |
| --------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| Fuzz every parser that reads external input (`pf-procfs`, upstream DTO normalizers, ffprobe JSON, pack extraction) with `cargo fuzz` in a nightly job.    | S    |
| Nightly compatibility run against real containers of each upstream (Sonarr, Radarr, SABnzbd, qBittorrent, Plex where licensing allows) in CI.             | M    |
| A soak test: 72 hours of `pf-dev --all --speed 60`, asserting flat memory and no growth in open file handles.                                             | S    |
| A media corpus for convert: a versioned set of small, awkward sample files (odd containers, broken timestamps, many tracks) run on every change.          | M    |
| Visual regression on the gallery and each module's pages in both themes, with a review step for intentional changes.                                      | S    |
| Module developer kit: `just new-module`, a template repository, and published `pf-sdk` and `@platform/web-sdk` so modules can live in other repositories. | M    |
| Reproducible, signed releases with a software bill of materials for the host and each pack.                                                               | S    |
| In-app diagnostics bundle: logs, versions, health and redacted configuration in one download for bug reports.                                             | S    |
