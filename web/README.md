# Web

Everything here runs in the browser. The plan is `docs/platform/02-FRONTEND.md`.

## Layout

```
web/
  shell/              SvelteKit static SPA. Embedded in the host. Contains no module UI.
  packages/
    sdk/              @platform/web-sdk: the module contract, the host object, the Vite preset
    ui/               @platform/ui: components on the design tokens, and formatters
modules/<id>/web/     one package per module, built into the module's pack
templates/module/web/ the template that `cargo xtask new-module` renders
```

pnpm workspaces cover `web/shell`, `web/packages/*` and `modules/*/web`. The workspace file
is `pnpm-workspace.yaml` at the repository root. `web/package.json` only holds shared scripts.

## How module UI reaches the browser

The shell never imports module code. A module's web bundle is served by the host at
`/m/<id>/<version>/` only while the module is installed. The shell reads the module list from
`GET /api/shell/manifest`, loads `/m/<id>/<version>/entry.js` with a dynamic `import()`, adds
`/m/<id>/<version>/assets/style.css` once, and mounts the page or widget the URL asks for.

The only things shared between the shell and a module are:

1. The CSS custom properties listed in `packages/sdk/TOKENS.md`.
2. The host object `window.__platform`, typed in `packages/sdk/src/host.ts`.

Both are versioned together as `web_api` 1.x. Each module bundles its own Svelte runtime.

## Commands

```
pnpm install
pnpm -C web/shell dev           # shell on :5173, /api and /m proxied to the host on :8484
pnpm -C web/shell build         # writes web/shell/build, embedded by the host
pnpm -C web/shell test          # Vitest
pnpm -C web/packages/ui test    # formatters and components
pnpm -C modules/demo/web build  # writes modules/demo/web/dist (entry.js, assets/)
```

## Rules

- Modules never call `fetch`, never open an `EventSource` and never touch `history`. They use
  `api`, `live`, `events` and `nav` from `@platform/web-sdk`.
- User-facing text lives in each package's `strings.ts`. Plain short sentences, sentence case.
- Numbers, bytes, rates, durations and times go through `@platform/ui/format`.
- The product name comes from `packages/sdk/src/brand.ts` only.
