# 02. Front end

Read `README.md` and `01-ARCHITECTURE.md` section 7 first.

## 1. Stack

Use the same major versions as the prior app `package.json` at `2a89ae9`, so components and tests
port with little change: Svelte 5 (runes), TypeScript 6, Vite 8, Tailwind CSS 4, Vitest 5,
`@testing-library/svelte`, `@lucide/svelte`, pnpm workspaces. The shell additionally uses
SvelteKit 3.

- Shell: `@sveltejs/adapter-static` with `fallback: 'index.html'`, `ssr = false`,
  `prerender = false`, `precompress: true`.
- Module web packages: plain Vite library builds (no SvelteKit), one ES module entry.
- Allowed runtime dependencies: `@lucide/svelte`, `uplot` (lazy loaded, analytics pages only).
  Nothing else. No daisyUI, no component library, no animation library, no state library.
- One self-hosted variable display font (keep Jost Variable from the prior app `fonts.css`) and
  the system UI stack for text. `font-variant-numeric: tabular-nums` on every changing number.

## 2. Packages and how module UI is loaded

**The shell contains no module UI.** A module's pages and widgets ship inside its pack and
are fetched from `/m/<id>/<version>/` only after the module is installed (README decision D3).

```
web/
  shell/                       SvelteKit app, embedded in the host
    src/
      lib/api/                 client.ts, events.ts, live.svelte.ts, generated/ (ts-rs, do not edit)
      lib/shell/               AppShell, SpaceRail, SectionTabs, ViewTabs, ModuleHost, CommandPalette,
                               nav.svelte.ts, transitions.ts, module-loader.ts, host-object.ts
      lib/styles/              tokens.css, themes.css, base.css, motion.css, navigation.css
      routes/
        (auth)/login  (auth)/setup
        (app)/+layout.svelte   the shell chrome
        (app)/settings/...     host pages: Modules, Connections, Users, Appearance, About
        (app)/activity/
        (app)/[...path]/+page.svelte    ModuleHost: every other URL is rendered by a module
    e2e/  perf/
  packages/
    ui/                        @platform/ui: the component library (section 7), charts, motion, format
    sdk/                       @platform/web-sdk: types and helpers for module packages
modules/<id>/web/              one package per module
  package.json  vite.config.ts
  src/
    entry.ts                   the module's exports (below)
    api.ts                     typed calls to /api/m/<id>/...
    pages/  widgets/  components/
    strings.ts
    mocks/                     fixture-backed handlers for tests and standalone dev
```

### 2.1 The module entry contract (`web_api` 1.x)

```ts
// @platform/web-sdk
export interface ModuleEntry {
	webApi: 1;
	pages: Record<string, PageLoader>; // key = RouteSpec.page from the manifest
	widgets: Record<string, WidgetLoader>; // key = widget id after the dot, e.g. "cpu"
	actions?: PaletteAction[]; // command palette entries
}
export type PageLoader = () => Promise<Mountable<PageProps>>;
export type WidgetLoader = () => Promise<Mountable<WidgetProps>>;
export interface Mountable<P> {
	mount(target: HTMLElement, props: P): { update(props: P): void; destroy(): void };
}
export interface PageProps {
	params: Record<string, string>;
	query: URLSearchParams;
	view: string | null;
}
export interface WidgetProps {
	size: 'S' | 'M' | 'L' | 'XL';
	config: unknown;
}
```

`@platform/web-sdk` exports `definePage(Component)` and `defineWidget(Component)`, which wrap a
Svelte component with Svelte's `mount` and `unmount` into a `Mountable`. A module's `entry.ts`
is a list of lazy imports:

```ts
import type { ModuleEntry } from '@platform/web-sdk';
export default {
	webApi: 1,
	pages: {
		containers: () => import('./pages/ContainersPage.svelte').then((m) => definePage(m.default)),
		detail: () => import('./pages/ContainerPage.svelte').then((m) => definePage(m.default))
	},
	widgets: {
		summary: () => import('./widgets/Summary.svelte').then((m) => defineWidget(m.default))
	}
} satisfies ModuleEntry;
```

Build rules for a module package (shared `vite.module.ts` preset in `@platform/web-sdk`):

- Output: `entry.js` (stable name), hashed chunks and one `style.css` under `assets/`.
- **Each module bundles its own copy of the Svelte runtime and of the `@platform/ui` components
  it uses.** Nothing is shared with the shell at the JavaScript module level. This costs some
  bytes per module and removes any version coupling: a module built last year keeps working.
- The only shared surfaces are (a) the CSS custom properties in section 5 and (b) the host
  object below. Both are versioned as `web_api`.
- Tailwind in a module package emits utilities only: no preflight and no theme variable
  definitions. Those come from the shell. **Verified recipe** (Tailwind 4.3.5, tested in a
  scratch build): a module's CSS entry is

  ```css
  @import 'tailwindcss/theme.css' layer(theme) reference;
  @import 'tailwindcss/utilities.css' layer(utilities);
  @import '../../web/packages/ui/tokens.css' reference; /* same @theme static file as the shell */
  @source './src';
  ```

  The `reference` imports let Tailwind know which class names exist without emitting the
  variables. The output contains only the classes the module uses (about 0.9 KB for a small
  page), each reading `var(--token, fallback)`, so colours and spacing follow the shell's theme
  and space accent at run time. Class names are not prefixed. The shell imports the full `tailwindcss` plus the same
  `tokens.css` and defines the variables once. Task P1.1 repeats this check in CI: a module
  build must contain no `--color-` or `--spacing` definitions, and a test page must render
  correctly in both themes with only the shell's variables.

### 2.2 The host object

The shell sets `window.__platform` before any module loads. `@platform/web-sdk` re-exports it with
types, so module code writes `import { api, live, toast } from '@platform/web-sdk'`.

| Member                         | Purpose                                                                     |
| ------------------------------ | --------------------------------------------------------------------------- |
| `webApi`                       | `{ major: 1, minor: n }`                                                    |
| `api(path, init)`              | The shell's fetch client (section 3.1)                                      |
| `live(key, fetcher, opts)`     | The shared live-query cache (section 3.2), returned as a subscribable store |
| `events.on(topic, fn)`         | The single shared event stream (section 3.3)                                |
| `nav.go(path)`, `nav.current`  | Navigation through the shell router, so transitions apply                   |
| `user`, `can(role)`            | Current user and role check                                                 |
| `toast`, `confirm`, `sheet`    | Shell overlays, so stacking and focus are managed in one place              |
| `beacon(el)`, `land`           | The two signature gestures (section 6.4)                                    |
| `prefs`                        | Theme, density, reduced motion, time format                                 |
| `widgets.mount(id, el, props)` | Mount another module's widget by id (added, `docs/DECISIONS.md` L6)         |

A module never opens its own `EventSource`, never calls `fetch` directly and never touches
`history`. An ESLint preset in `@platform/web-sdk` enforces this.

### 2.3 `ModuleHost` (the catch-all route)

1. Match the URL against every installed module's `RouteSpec.pattern` from the manifest
   (longest match wins). No match: the shell's 404 page.
2. Module not running: show the "Module unavailable" state with its health message.
3. `module-loader.ts`: `import('/m/<id>/<version>/entry.js')` (cached per version), inject
   `<link rel="stylesheet" href="/m/<id>/<version>/assets/style.css">` once, check `webApi`.
4. Call `entry.pages[page]()` then `mount(target, props)`. On URL changes within the same page
   call `update(props)`. On leaving call `destroy()`.
5. Errors from load or mount render the shell's error state with a retry. A module bundle can
   never blank the shell.

Preloading: on hover or touchstart of a nav link the shell adds `<link rel="modulepreload">`
for that module's entry and calls the page loader. When idle it preloads the entries of the
other sections in the current space. Because `mount` is synchronous once the page chunk is
loaded, the mount happens inside the view transition callback (section 6.2).

When a module is disabled, the shell drops it from the nav on the `shell.manifest` event,
removes its stylesheet link, clears its loader cache and its live-query entries.

### 2.4 Standalone module development

`pnpm -C modules/<id>/web dev` runs a small harness from `@platform/web-sdk/dev`: the real
shell styles, a fake host object, and the module's `mocks/` handlers serving the shared
`fixtures/`. Pages and widgets can be built and tested without the host or any other module.

## 3. Data layer

All of this lives in the shell and is reached by modules through the host object.

### 3.1 Client

`lib/api/client.ts`: one `api<T>(path, init?)` function. It prefixes `/api`, sends
`X-PF-Request: 1` on non-GET, parses the error envelope into `ApiError { status, code, message }`,
and redirects to `/login` on 401. Each module's `api.ts` wraps it with typed functions that
use the module's generated types (`cargo xtask gen-types` writes them to
`modules/<id>/web/src/generated/`).

### 3.2 Live queries

`lib/api/live.svelte.ts` exports `live<T>(key, fetcher, { topic })`:

- Returns an object `{ data, updatedAt, stale, error, loading, refresh() }` exposed to modules
  as a store contract (`subscribe`), so it works across separately bundled Svelte runtimes.
  `@platform/web-sdk` wraps it back into runes for module code.
- Results are cached in a `Map` by `key`. A second page that asks for the same key renders the
  cached value in the same frame and revalidates in the background.
- When `topic` is set, the query subscribes through `events.ts`. An event whose payload is the
  full snapshot replaces `data`. An event without data triggers `refresh()`.
- Entries with no subscriber are dropped after 5 minutes. Keys are namespaced by module id.

This is what makes section switches instant: a page shows its last known data immediately.
The prior app could not cache this way because it had no change signal (`design-assets/NAVIGATION.md`,
"Not done"). The event hub provides one.

### 3.3 Event stream

`lib/api/events.ts` owns one `EventSource`. It tracks the set of wanted topics. When the set
changes it reconnects with the new `?topics=` list, debounced by 150 ms. On `open` after a
reconnect and on `resync` it calls `refresh()` on every active live query. On error it backs
off 1s, 2s, 5s, 10s. When the tab is hidden for more than 60s it closes the stream and
reopens on focus. Updates are coalesced into one delivery per animation frame per topic.

### 3.4 Mocks

`pnpm -C web/shell dev:mock` runs the shell without a backend against a fake manifest.
Module packages use their own harness (section 2.4). Vitest uses the same mock handlers and
the shared `fixtures/` files, so front-end and back-end tests agree.

## 4. Navigation

### 4.1 Model

Owner requirement (2026-11-28): modules appear in a **sidebar** under their own names, and a
module's views open from a short menu under it, as in the Radarr sidebar. Three levels, all
generated from `GET /api/shell/manifest`.

| Level                 | Desktop (1024px and up)                                                    | Tablet (640 to 1023px)                         | Phone (under 640px)                                    |
| --------------------- | -------------------------------------------------------------------------- | ---------------------------------------------- | ------------------------------------------------------ |
| 1. Spaces (groups)    | Group headings in the sidebar (Home, Media, Server, Tools)                 | Icon rail with a divider between groups        | Bottom bar, up to 5 items; a group opens a module list |
| 2. Modules (sections) | Sidebar items: icon and label, 232px wide, collapsible to a 64px icon rail | Icons only; the label shows on hover and focus | The list sheet; the module name is the page title      |
| 3. Views              | Nested under the active module in the sidebar (one module open at a time)  | Tab row below the title                        | Scrolling tab row below the title                      |

Layout (desktop, expanded):

```
+--------------------+----------------------------------------------------+
| logo               |  Movies                     [search] [bell] [user] |
+--------------------+----------------------------------------------------+
| HOME               |  page content for the selected view                |
|   Dashboard        |                                                    |
| MEDIA              |                                                    |
|   Movies        3  |                                                    |
|     Movies         |                                                    |
|     Activity       |                                                    |
|     Wanted         |                                                    |
|     Settings       |                                                    |
|   TV Shows         |                                                    |
|   Music            |                                                    |
|   Games            |                                                    |
|   Playback         |                                                    |
| SERVER             |                                                    |
|   Overview ...     |                                                    |
| TOOLS ...          |                                                    |
+--------------------+                                                    |
| Activity  Settings |                                                    |
+--------------------+----------------------------------------------------+
```

The sidebar replaces the earlier icon rail plus section tab row on desktop, because a vertical
list scales to many modules where a tab row does not, and it is the layout the owner knows.
Tablet and phone keep a compact form of the same structure.

### 4.2 Rules

- **Spaces** come from the manifest's `spaces`, ordered by `order`, and are the group headings
  of the sidebar. A space with no visible module is not shown. The global Activity and Settings
  entries are pinned at the bottom of the sidebar and are not spaces.
- **Overflow.** On desktop the sidebar scrolls; groups can be collapsed and the state is saved in
  `user.prefs.nav`. The phone bar shows 4 groups plus "More". Users can reorder modules within
  a group and pin favourites to the top in Settings, Appearance.
- **Clicking a module** opens the last view the user visited in it (`sessionStorage`), or its
  first view, and expands its views in the sidebar. Only the active module is expanded.
- **Modules** come from `nav` entries with that space, ordered by `order`. Collapsing the
  sidebar shows icons only, with accessible names and tooltips.
- **Views** come from the entry's `views`. A view is a real URL
  (`/media/downloads/usenet`), so it is linkable and the back button works.
- **Selection is immediate.** The active state follows the navigation target, not the loaded
  page: read `navigating.to` so the rail and the tab ink move on the next frame after a click.
  Port the prior app's `shell/nav-url.svelte.ts`.
- **Badges.** An entry with `badge_topic` shows a count pill or a tone dot from the latest
  event payload `{ count?: number, tone: 'neutral'|'info'|'warn'|'error' }`. The space icon
  shows a dot with the worst tone among its sections. Badges change with a 160 ms cross-fade
  and do not pulse.
- **Health.** A module whose health is `degraded` or `down` adds a warn or error dot to its
  sections. Hovering shows the message.
- **Keyboard.** `g` then `h/m/s/t` jumps to a group's last module. `[` and `]` move between
  modules, `1` to `9` select a view. `Cmd/Ctrl+K` opens the command palette. Up and down arrows
  move through the sidebar list (roving tabindex); right arrow expands, left collapses. All of
  it is listed in a `?` help sheet.
- **Command palette.** Indexes every nav entry and view, every module's declared actions
  (the entry's `actions`), containers, arr instances and links. Fuzzy
  match, recent items first, runs entirely on the client.
- **Accessibility.** The sidebar is `<nav aria-label="Main">`; each group is a list with a
  heading, the active module has `aria-current="page"` and its views are a nested list
  (these are links, not ARIA tabs). On tablet and phone the view row uses the same pattern.
  Focus moves to the page `<h1>` after navigation. A skip link targets `<main>`.

### 4.3 Near-term map

| Space   | Module (sidebar name) | Path               | Pack                            | Views                                                                      |
| ------- | --------------------- | ------------------ | ------------------------------- | -------------------------------------------------------------------------- |
| Home    | Dashboard             | `/`                | `dashboard`                     | none                                                                       |
| Media   | Movies                | `/media/movies`    | `movies` (Radarr source)        | Movies, Activity, Wanted, Settings                                         |
| Media   | TV Shows              | `/media/tv`        | `tv` (Sonarr source)            | TV Shows, Activity, Wanted, Settings                                       |
| Media   | Music                 | `/media/music`     | `music` (Lidarr source)         | Artists, Activity, Wanted, Settings                                        |
| Media   | Books                 | `/media/books`     | `books` (Readarr source)        | Books, Activity, Wanted, Settings                                          |
| Media   | Games                 | `/media/games`     | `games`                         | Games, Activity, Wanted, Settings                                          |
| Media   | Playback              | `/media/playback`  | `plex-core` and view packs      | Now Playing, History, Users, Libraries, Quality                            |
| Media   | Indexers              | `/media/indexers`  | `indexers` (Prowlarr source)    | Indexers, Activity, Settings                                               |
| Media   | Subtitles             | `/media/subtitles` | `subtitles`                     | Wanted, Library, History, Providers, Profiles                              |
| Media   | Audio                 | `/media/audio`     | `audio-tracks`                  | Wanted, History, Profiles                                                  |
| Server  | Overview              | `/server`          | `system`                        | none                                                                       |
| Server  | Array                 | `/server/array`    | `unraid`                        | Disks, Pools, Parity                                                       |
| Server  | Shares                | `/server/shares`   | `unraid`                        | none                                                                       |
| Server  | Docker                | `/server/docker`   | `docker`                        | Containers, Stats                                                          |
| Server  | VMs                   | `/server/vms`      | `unraid`                        | none                                                                       |
| Server  | Alerts                | `/server/alerts`   | `unraid`                        | none                                                                       |
| Tools   | Flows                 | `/tools/flows`     | `convert` (see `05-CONVERT.md`) | Overview, Files, Flows, Libraries, Scripts, Workers, Reports, Trash        |
| Tools   | Apps                  | `/tools/apps`      | `links`                         | none                                                                       |
| Tools   | Share                 | `/tools/share`     | `share`                         | Share, Active, History                                                     |
| Private | (locked space)        | `/private`         | `private`                       | Library, Activity, Wanted, Settings (Browse and Performers inside Library) |

There is no Downloads entry. Download clients (Usenet and torrent) work behind the scenes and
the owner never needs to open them: their details and analytics appear inside the Movies, TV
Shows, Music and Books modules (section 4.6). Each module and each view is delivered by the
pack named in `03-MODULES.md`, "Pack decomposition". A module whose pack is not enabled is absent from the sidebar. Every module
that has settings or connections also gets a final **Settings** view (section 4.5), even
where the table does not list one.

### 4.4 The module menu convention

Media managers (Movies, TV Shows, Music, Books, Games, Private) share one menu, modelled on
the Radarr sidebar. Other modules (Playback, Server) define the views that suit them.

| View      | Id         | Route                    | Contents                                                                                                                                                                                                                   |
| --------- | ---------- | ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| (library) | `library`  | `/media/movies`          | Named after the module's noun (Movies, TV Shows, Artists, Books, Games). Poster grid, table and, where it applies, calendar modes; filters, sort, search; an "Add new" button that opens a sheet; item detail by drill-in. |
| Activity  | `activity` | `/media/movies/activity` | Queue, History, Blocklist and Analytics as a segmented control inside the page (query `?tab=`, not separate nav entries). Details of the download client for each item and the analytics are in section 4.6.               |
| Wanted    | `wanted`   | `/media/movies/wanted`   | Missing and Cutoff unmet as a segmented control, with bulk "Search selected" and "Search all".                                                                                                                             |
| Settings  | `settings` | `/media/movies/settings` | Module-scoped settings, section 4.5.                                                                                                                                                                                       |

- The first view is the module's landing page. Calendar and Add New are part of it, not
  separate menu entries, so the menu stays at four items.
- Several instances of one source (for example Radarr HD and Radarr 4K) appear as filter
  chips in these views, not as separate sidebar entries.
- The command palette lists views as "Movies: Wanted" and so on.
- A module declares these through `NavView.standard` (ARCH 3.6) so the shell supplies the
  icons and order and the palette can recognise them.

### 4.5 Module-scoped settings

Owner requirement (2026-11-28): settings stick with the module.

- Everything a module owns lives in that module's database and shows only in that module's
  Settings view: its settings, its connections, saved filters, column and layout choices.
  They survive disable and enable and module updates. "Delete data" is the only thing that
  removes them. They export and import with the module (ARCH 20.6).
- Two scopes. A `module` setting is shared by everyone and admin-only by default. A `user`
  setting is one user's preference for that module (poster size, default view mode).
- The shell supplies the Settings view for any module that declares settings or connection
  kinds: sections generated from `SettingSpec`, the connection list with test buttons, the
  module's version, health and logs, and a "Reset settings" and "Delete data" area. A module
  may supply its own `settings` page and embed the generated sections in it.
- The global Settings entry at the bottom of the sidebar holds only host-level things:
  Modules, Users and tokens, Appearance, notification channels, Backups, About. The Modules
  page links each module to its own Settings view.
- Standard sections for a media manager in its first release (remote source): Connections,
  Download clients (when a download pack is installed), Display, Alerts, Source (remote or native, and the migration stage, see
  `08-NATIVE-MEDIA-STACK.md` section 3.2) and About. Anything the remote application owns, such
  as quality profiles or indexers, is shown as a link that opens that application. As native
  packs arrive they contribute more sections to the same Settings view (Media management,
  Profiles, Custom formats, Indexers, Download clients, Naming, Import lists) through the
  `settings.section` capability, so the Settings view grows without the module changing.

### 4.6 Download clients stay behind the scenes

Owner requirement (2026-11-28): the owner never needs to see or use a Usenet or torrent client.
They work with the Movies, TV Shows, Music and Books modules (the Radarr and Sonarr experience),
and the download details and analytics are inside those modules.

- **No sidebar entry.** The download client packs and the `downloads` analytics pack add no
  navigation. The optional standalone views (queue, Usenet, Torrents, history) exist as view
  packs that are not installed by default; an admin who wants a raw client view can enable them
  and they then add a Downloads entry.
- **Activity, Queue.** Each queue row is the module's own item (a movie, an episode) with the
  state of its download joined in by download id: protocol (Usenet or torrent), client name,
  state (queued, downloading, paused, verifying, repairing, extracting, seeding, stalled,
  failed), speed, ETA, size and progress, and for torrents seeds, peers and ratio. Expanding a
  row shows the detail: client, category, tracker or Usenet server, save path, errors and the
  history of that download. Row actions (pause, resume, remove, with blocklist option) go
  through the client packs and are admin only and audited.
- **Activity, History.** Grabs, imports and failures, each with the download that carried it
  (protocol, client, indexer or tracker, average speed, duration).
- **Activity, Analytics.** Scoped to this module's downloads: current speed (down and up), a
  30 day volume chart split by protocol, success rate and common failure reasons, average and
  peak speed, per Usenet server volume and article success, per tracker uploaded, downloaded
  and ratio, seeding size and stalled items, and indexer performance for this module's grabs.
  Components live in `web/packages/media-ui` and are shared by every media module.
- **Library item detail** shows the download history of that item with the same details.
- **Settings, Download clients.** Connecting and testing Usenet and torrent clients, and which
  client category belongs to this module (for example movies or tv). The section is contributed
  by the `downloads` pack to the Settings view of each media module it targets
  (`settings.section` with `targets`), so one client serves Movies and TV, while the client
  connections stay stored with the `downloads` pack and survive disable and enable.
- **Zero-step setup.** When a Radarr or Sonarr connection is added, the module reads that
  application's download client list (names, hosts, ports, protocols; credentials are not
  returned) and offers to create matching client connections, asking only for the credentials.
- **Attribution.** A download belongs to a module through its download id as reported in the
  source application's queue and history, with the client category as the fallback.
- **Dashboard.** The `downloads` pack may still provide global widgets (speed, volume, ratio).

## 5. Design tokens

Dark is the default and the reference. Light is supported from the same tokens. Colours are
OKLCH. Tailwind 4 `@theme` exposes them as utilities.

### 5.1 Colour

```css
/* styles/themes.css: dark (default) */
:root,
:root[data-theme='dark'] {
	--bg-0: oklch(0.155 0.012 250); /* app background */
	--bg-1: oklch(0.195 0.013 250); /* cards, rail */
	--bg-2: oklch(0.235 0.014 250); /* raised: popovers, hovered cards */
	--bg-3: oklch(0.285 0.015 250); /* pressed, selected rows */
	--line-1: oklch(1 0 0 / 0.07); /* hairlines */
	--line-2: oklch(1 0 0 / 0.12); /* control borders */
	--text-1: oklch(0.965 0.004 250);
	--text-2: oklch(0.76 0.01 250);
	--text-3: oklch(0.6 0.012 250);
	--ok: oklch(0.78 0.15 155);
	--warn: oklch(0.83 0.15 85);
	--error: oklch(0.68 0.2 25);
	--info: oklch(0.76 0.12 240);
	--accent-brass: oklch(0.82 0.12 82);
	--accent-teal: oklch(0.8 0.11 195);
	--accent-coral: oklch(0.74 0.15 32);
	--accent-violet: oklch(0.74 0.13 295);
	--accent: var(--accent-brass); /* overridden per space, below */
	--accent-soft: color-mix(in oklch, var(--accent) 16%, transparent);
	--on-accent: oklch(0.18 0.02 250);
}
:root[data-space='server'] {
	--accent: var(--accent-teal);
}
:root[data-space='media'] {
	--accent: var(--accent-coral);
}
:root[data-space='tools'] {
	--accent: var(--accent-violet);
}

:root[data-theme='light'] {
	--bg-0: oklch(0.975 0.004 250);
	--bg-1: oklch(1 0 0);
	--bg-2: oklch(0.985 0.003 250);
	--bg-3: oklch(0.94 0.006 250);
	--line-1: oklch(0 0 0 / 0.07);
	--line-2: oklch(0 0 0 / 0.14);
	--text-1: oklch(0.2 0.015 250);
	--text-2: oklch(0.42 0.015 250);
	--text-3: oklch(0.55 0.012 250);
	--ok: oklch(0.52 0.14 155);
	--warn: oklch(0.58 0.13 75);
	--error: oklch(0.52 0.2 27);
	--info: oklch(0.5 0.14 245);
	--accent-brass: oklch(0.56 0.11 75);
	--accent-teal: oklch(0.5 0.1 200);
	--accent-coral: oklch(0.55 0.17 32);
	--accent-violet: oklch(0.5 0.16 295);
	--on-accent: oklch(0.99 0 0);
}
```

Rules:

- `data-space` is set on `<html>` from the navigation target, so the accent changes with the
  space. The accent is used for: the active rail item, the tab ink, primary buttons, focus
  rings, chart series 1, and the beacon tint. Nowhere else. Surfaces stay neutral.
- Status colours mean status only. Never use `--ok` as decoration.
- Chart palette: series 1 is `--accent`; series 2 to 6 are the other accents then `--info`
  and `--text-3`. Port the prior app's `src/lib/styles/contrast.test.ts` and extend it: every text
  colour on every background it is used on meets WCAG AA (4.5:1 body, 3:1 large and UI) in
  both themes. These values are a starting point; if the test fails, adjust lightness only and
  keep hue and chroma.
- Elevation is tonal, not shadow-heavy: a higher surface is a lighter `--bg-n` plus a
  `--line-1` border. One shadow token for floating layers:
  `--shadow-float: 0 8px 30px oklch(0 0 0 / 0.35), 0 0 0 1px var(--line-1)`.
- Media detail pages may set `--ambient` from artwork (later modules). The shell reserves the
  variable and a 20% blended header background for it.

### 5.2 Type, space, shape

- Type scale: port the `@theme` block of the prior app `src/lib/styles/tokens.css` unchanged
  (hero, large-title, display, title-1 to 3, headline, body, callout, and below). Add
  `--text-metric: 2rem / 2.25rem, 600, tabular-nums, -0.02em` for the big number in a stat
  tile, and `--text-metric-s: 1.25rem / 1.5rem`.
- Spacing: 4px base. Page gutter 24px desktop, 16px phone. Card padding 16px. Grid gap 16px
  desktop, 12px phone.
- Radius: `--radius-sm: 6px` (chips, inputs), `--radius-md: 10px` (buttons, rows),
  `--radius-lg: 14px` (cards), `--radius-xl: 20px` (sheets, dialogs). Do not name a token
  `--radius-s` or `--radius-l`: Tailwind reads those as the start-side and left-side corner
  utilities (`rounded-s`, `rounded-l`) and the class then rounds one side only. This was
  found by test (see section 2.1, Tailwind recipe). The same check applies to every token name
  in `tokens.css`: before adding one, make sure the class it generates does not already mean
  something in Tailwind.
- Hit targets at least 40px on pointer devices and 44px on touch.
- Density: tables use 40px rows by default and 32px in "compact" (a user preference).

## 6. Motion

### 6.1 Carried over from the prior motion system (unchanged rules)

Read `design-assets/motion-plan.md` sections A2 to A4 and open `design-assets/motion-mock.html`.

1. Hard loads are still. Nothing animates on the first document render.
2. Nothing loops. Every animation runs once and ends. Progress is shown by real movement.
3. One sequence at a time. A transition plus one staggered group, finished within 600 ms.
4. Only `transform` and `opacity` animate. Never layout properties.
5. `prefers-reduced-motion: reduce` collapses everything to an instant state change or a
   120 ms opacity fade. A test asserts no transform animation is registered in that mode.

Tokens (port `--duration-*`, `--ease-*`, `--shift-*`, the two `linear()` springs, and
`stagger()` from the prior app; values are in `motion-plan.md` section A3):

| Token                   | Value | Use here                                      |
| ----------------------- | ----- | --------------------------------------------- |
| `--duration-instant`    | 100ms | Press                                         |
| `--duration-fast`       | 160ms | Hover, colour, badge change, anything leaving |
| `--duration-base`       | 240ms | Landing, tab ink, dialog entrance             |
| `--duration-slow`       | 360ms | Sheets, space change, gauge settle            |
| `--duration-deliberate` | 500ms | Shared-element morph, ticker, chart draw      |
| `--duration-sweep`      | 700ms | Beacon                                        |
| `--shift-s`             | 8px   | Landing rise, drill in and out                |
| `--shift-m`             | 16px  | Section change, horizontal                    |
| `--depth-scale` (new)   | 0.985 | Space change: old page recedes                |

### 6.2 New: a spatial grammar tied to the navigation level

The kind of movement tells the user which level changed. Implemented with the View
Transitions API in `lib/shell/transitions.ts` in the shell: SvelteKit `onNavigate` classifies the
navigation, sets `document.documentElement.dataset.nav`, and starts
`document.startViewTransition`. CSS in `styles/navigation.css` picks the animation.

| Navigation                           | `data-nav`     | Old page                                       | New page                                      |
| ------------------------------------ | -------------- | ---------------------------------------------- | --------------------------------------------- |
| Space to space                       | `space`        | fades out and scales to `--depth-scale`, 160ms | fades in and scales from 1.015 to 1, 360ms    |
| Section to a section further right   | `section-next` | fades out, moves left `--shift-m`, 160ms       | fades in from right `--shift-m`, 240ms        |
| Section to a section further left    | `section-prev` | mirror of the above                            | mirror                                        |
| View to view                         | `view`         | cross-fade only, 160ms                         | cross-fade, content below the header only     |
| List to detail                       | `drill`        | fades out, 160ms                               | rises `--shift-s`, 240ms, plus shared element |
| Back to the list                     | `return`       | fades down `--shift-s`, 160ms                  | fades in, shared element returns              |
| First load, same URL, reduced motion | (none)         | no transition                                  | no transition                                 |

Details:

- `view-transition-name` assignments: `rail` on the space rail, `topbar` on the top bar,
  `tabs` on the section tab row, `page` on `<main>`. Rail, top bar and tabs get
  `animation: none` so the chrome never cross-fades or moves; only `page` animates.
- **Tab ink.** The active section's underline is one element with
  `view-transition-name: tab-ink`. The browser morphs it between positions (240 ms,
  `--ease-spring-snappy`). The same for the rail's active pill (`rail-ink`) and the view
  segmented control (`view-ink`). Outside a view transition (keyboard focus moves, resize) it
  is positioned with a CSS transform transition.
- **Heavy pages.** The prior app measured that snapshotting a large grid delays content by 0.3 to
  0.7 s on a slow CPU (`design-assets/NAVIGATION.md`). Keep that lesson: a page that sets
  `data-heavy` on its root (long tables, big grids) is excluded from the view transition and
  uses the skeleton layer instead (port `route-skeleton.ts` and its timing: selection next
  frame, skeleton at 100 ms, progress bar at 150 ms).
- A navigation that completes from the live-query cache in under 100 ms shows no skeleton
  and no progress bar.

### 6.3 New: telemetry motion

Used by Server and analytics pages. Each runs once per data change.

| Primitive     | File                  | Behaviour                                                                                                                                                                                     |
| ------------- | --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ticker        | `motion/ticker.ts`    | A number animates from its old to its new value over 400 ms with `ease-standard`, using `requestAnimationFrame` and formatted text. Skipped if the tab is hidden or the change is under 0.5%. |
| Gauge         | `ui/charts/Gauge`     | An SVG arc. The value changes through `stroke-dashoffset` with the gentle spring, 360 ms. Colour steps at thresholds (ok, warn, error) with a 160 ms fade.                                    |
| Sparkline     | `ui/charts/Sparkline` | New points shift the path left with one `transform` transition equal to the sample interval, so the line appears to flow without a loop.                                                      |
| Chart draw    | `ui/charts/*`         | On Landing only, an area or line chart reveals left to right with a `clip-path` inset over 500 ms. Never on data refresh.                                                                     |
| Status change | `ui/StatusDot`        | Colour cross-fades in 160 ms. A change to error adds one 500 ms ring "ping" (the `ping`), once.                                                                                               |
| Row change    | `ui/DataTable`        | A row whose key cell changed gets a 700 ms background tint that fades out (the Beacon colour at 12%). New rows Land. Removed rows fade in 160 ms.                                             |

### 6.4 Landing and Beacon in this app

- Landing (`motion/arrival.ts`, port of the platform arrival window): after a client navigation,
  for 600 ms, elements with `use:land` rise 8px and fade in, 30 ms apart, capped at 8 items.
  On the dashboard the widgets Land in reading order.
- Beacon (`motion/beacon.ts`): one light band crosses the element in 700 ms and a check mark
  pops in. Used for: a connection test passing, a conversion job finishing, a container
  reaching "running" after a start, a download completing in a visible list, setup complete.
  Nothing else celebrates.

## 7. Component library (`@platform/ui`)

Every component: typed props, tokens only (no raw colours), keyboard support, visible focus
ring, both themes, a Vitest test, and an entry on the gallery page `/settings/dev/gallery`
(dev builds only) that shows all states. The gallery is the visual regression target for
Playwright screenshots.

| Group       | Components                                                                                                                                                             |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Layout      | `Page` (title, subtitle, actions, view tabs slot), `Card`, `Section`, `Grid`, `Stack`, `Divider`, `Toolbar`                                                            |
| Actions     | `Button` (primary, secondary, ghost, danger; sizes s, m), `IconButton`, `Menu`, `SegmentedControl`, `Toggle`, `ConfirmDialog` (types the target name for danger)       |
| Inputs      | `TextField`, `SecretField` (write-only, shows "Saved"), `Select`, `Checkbox`, `Slider`, `PathPicker`, `DurationField`, `SearchField`, `Form` (from `SettingSpec`)      |
| Display     | `StatTile`, `StatusDot`, `Badge`, `Chip`, `Meter`, `ProgressBar` (transform based), `KeyValue`, `Avatar`, `Icon`, `Tooltip`, `Timestamp`, `Bytes`, `Rate`              |
| Data        | `DataTable` (virtualized above 200 rows, sortable, sticky header, column visibility, row actions, compact mode), `EmptyState`, `ErrorState`, `StaleBanner`, `Skeleton` |
| Overlays    | `Dialog`, `Sheet` (bottom on phone, side on desktop), `Popover`, `Toast`, `CommandPalette`                                                                             |
| Charts      | `Sparkline`, `AreaChart`, `BarList`, `Donut`, `Gauge`, `Heatmap` (calendar), `TimeSeries` (uPlot, zoom and range select)                                               |
| Shell       | `SpaceRail`, `SectionTabs`, `ViewTabs`, `TopBar`, `NotificationBell`, `UserMenu`, `MobileTabBar`, `RouteSkeleton`, `NavigationProgress`                                |
| Connections | `ConnectionList`, `ConnectionForm` (generic, from `ConnectionKind`), `TestButton` (Beacon on success)                                                                  |

### 7.1 Interactive components: ARIA patterns and vendored primitives

Decided with the owner: keep the own component library, and build the interactive components
to the W3C ARIA Authoring Practices (APG) patterns, vendoring a maintained headless
primitives library where one exists instead of depending on it at run time.

**Scope.** Dialog, alert dialog, sheet, menu, popover, tooltip, tabs, select, combobox,
command palette, toggle and segmented control, slider, checkbox, switch, toast region,
disclosure. The shell navigation (links, not ARIA tabs, see section 4.2) is not in this list.

**Rules.**

1. Each component has a **keyboard and semantics contract** written first as a table in its
   test file, copied from the matching APG pattern: roles, states and properties, which
   element takes focus on open, key by key behaviour, what closes it, where focus returns.
   Tests assert the table through Testing Library queries by role and name, and with the
   keyboard (no mouse). A component without its table is not done.
2. Focus: a modal traps focus and restores it to the opener; outside content is inert while a
   modal is open; Escape closes the topmost layer only; a layer stack is shared through the
   host object so layers from different module bundles stack correctly (section 2.2).
3. Positioning (menus, popovers, tooltips) uses one shared positioning helper, flips and
   shifts at viewport edges, and works inside scrolling containers and at 200% zoom.
4. Reduced motion collapses every open and close animation (section 6.1). Tooltips and
   popovers never animate position, only opacity.
5. Touch: hit targets of 44px, no hover-only behaviour; a tooltip's content is also reachable
   by focus and, for essential information, is not tooltip-only.
6. Every one of them is exercised by the accessibility run in P6.1 (axe on every page and on
   the gallery's open states) with zero serious violations.

**Vendored primitives.** Candidates, checked on the package registry on 2026-11-28 (licence
and last release; not code-reviewed):

| Candidate                         | Licence | Last release      | Shape                                                         | Notes                                                                                                                           |
| --------------------------------- | ------- | ----------------- | ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| `bits-ui`                         | MIT     | 2026-11-21 (2.22) | Svelte 5 components, headless                                 | Small dependency set (`runed`, `svelte-toolbelt`, `tabbable`, floating-ui). Largest package, but each component is tree-shaken. |
| `@zag-js/*` with `@zag-js/svelte` | MIT     | 2026-11-22 (1.49) | Framework-agnostic state machines plus a small Svelte adapter | Per-component packages (about 50 to 155 KB unpacked each). More wiring to write, very explicit about APG behaviour.             |
| `@floating-ui/dom`                | MIT     | 2026-07-11        | Positioning only                                              | Used by both of the above; usable alone for rule 3.                                                                             |
| `@melt-ui/svelte`                 | MIT     | 2025-03-28        | Older builder API                                             | Not recommended: last release is eight months old and it predates the Svelte 5 line.                                            |

**The decision is a time-boxed spike inside P1.4** (one day): build dialog, menu and select
from each of the first two candidates, vendored, and compare against the budgets (a route
chunk of at most 70 KB gzip, section 9, with the module's own Svelte runtime included), the
quality of keyboard behaviour against the contract tables, and how much of the source needs
patching to follow our tokens and motion rules. Default if the spike is inconclusive:
`bits-ui`, because it needs the least wiring. Record the outcome in `docs/STATUS.md`.

**How vendoring works.**

- Copy only the source of the components used into `web/packages/ui/vendor/<name>/`, together
  with the upstream licence file. Add the package name, version, upstream commit and licence
  to `THIRD-PARTY-NOTICES.md`, which the build copies into every pack and the About page
  shows. MIT requires the copyright and licence notice to stay with the copied code.
- Vendored code is not edited in place beyond what is needed. Our wrappers in
  `web/packages/ui/src/` apply tokens, motion and the host-object layer stack. Local patches
  are listed in `vendor/<name>/PATCHES.md` so an update can be re-applied.
- No import of the package name exists anywhere: `cargo xtask boundaries` (web check) fails on
  a bare import of a vendored package, so nothing can start depending on it at run time.
- Updates are deliberate: a quarterly review compares the upstream changelog with the
  patches, and a security advisory triggers one immediately.
- The vendored source is subject to the same lint, type check and tests as our own code. The
  brand check (ARCH section 21) also scans it; third-party names that appear only in licence
  files and `THIRD-PARTY-NOTICES.md` are allow-listed, nowhere else.

Every data view handles five states explicitly: loading (skeleton shaped like the content),
empty (what it is and how to set it up), error (message and retry), stale (banner with the
age, data still shown), and ready.

Chart rules: load the `dataviz` guidance before building charts. Axis labels use `--text-3`,
grid lines `--line-1`, no chart borders, values in tooltips use the formatters in
`@platform/ui/format`, and every chart has a text alternative (`aria-label` with the headline value).

## 8. Dashboard

- A 12 column grid on desktop, 6 on tablet, 2 on phone. Widget sizes: S 3x2, M 6x2, L 6x4,
  XL 12x4 (columns by rows, row height 88px). On narrower grids sizes clamp to the grid width.
- Layout is an ordered list `[ { widget_id, size, config } ]` saved per user through
  `PUT /api/m/dashboard/layout`. CSS grid with `grid-auto-flow: dense` places items.
- Edit mode: add from a gallery sheet grouped by module, remove, resize through a size menu,
  reorder by drag (pointer events with a transform-based placeholder) and by keyboard (move
  earlier, move later buttons). A widget of a disabled module is hidden, not deleted.
- A widget is a Svelte component in `modules/<id>/web/src/widgets/`, exported through the
  module entry (section 2.1) and mounted by the dashboard with props `{ size, config }`. It
  uses `live()` for data. It must render in all sizes it declares, show
  its own skeleton, and never throw: the host wraps each widget in an error boundary that
  shows a small error tile.
- First run seeds a default layout from the enabled modules' widgets.

## 9. Front-end performance budgets

Measured by `web/perf/*.spec.ts` with Playwright against `pf-dev --all --seed`, Chrome,
1280x800, 4x CPU throttle. Run in CI (`just e2e`).

| Budget                                                                              | Limit            |
| ----------------------------------------------------------------------------------- | ---------------- |
| Shell JavaScript (entry plus root layout), gzip                                     | 110 KB           |
| A module's `entry.js` plus its first page chunk, gzip (includes its Svelte runtime) | 90 KB            |
| Module UI code present in the shell bundle                                          | none             |
| Any route chunk, gzip (uPlot counts on pages that use it)                           | 70 KB            |
| CSS total, gzip                                                                     | 30 KB            |
| Largest Contentful Paint, cold load of `/`, local network                           | 1200 ms          |
| Click on a space or section to selection change                                     | next frame       |
| Click to content for a section with cached data                                     | 100 ms           |
| Click to content for a section without cached data                                  | 400 ms           |
| Long tasks during a navigation                                                      | none over 100 ms |
| Dropped frames during any transition (4x throttle)                                  | under 10%        |
| Dashboard with 16 widgets: scripting time per SSE tick                              | 8 ms             |
| Idle tab CPU (events arriving, nothing changing on screen)                          | near zero        |

Techniques that are required, not optional:

- Preload route code on hover and touchstart (`data-sveltekit-preload-code="hover"`), and
  preload every section of the current space when idle.
- Virtualize any list that can exceed 200 rows.
- Coalesce SSE updates into one render per animation frame (`events.ts` batches by topic).
- Do not render charts that are off screen (`IntersectionObserver`).
- `content-visibility: auto` on dashboard widgets and long sections.
- Images (container icons, posters): fixed dimensions, `loading="lazy"`, `decoding="async"`.
  Proxied and cached by the server at `/api/shell/img?url=` with a size cap and an allow list
  of connection hosts.
- A service worker caches the shell and immutable assets (port the prior app's `src/lib/pwa`). The
  app is installable and opens instantly on repeat visits.

## 10. Internationalization and text

English only for now. Keep all user-facing strings in each package's `strings.ts` (a plain
object) so a later move to Paraglide is mechanical. Use sentence case. Numbers, bytes, rates,
durations and dates go through `@platform/ui/format` and respect the browser locale and a 12/24 hour
preference.
