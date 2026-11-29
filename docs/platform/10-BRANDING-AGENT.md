# 10. Branding agent: brief (do not start yet)

A dedicated agent gives the product its name and identity. The owner chose the name
**Aardvaarkaar** (2026-11-29). Branding is deliberately postponed so that features are not
disturbed by churn.

## 1. When to start

**Do not start until the owner says the first module is complete.** "The first module" means
the first real feature module after the demo and the dashboard: by default the Server
overview module (`system`, tasks P2.2 and P2.3), finished to the definition of done at the
end of `04-TASKS.md` and installed by the owner. If the owner means a different module, the
owner will say so when giving the go.

Until that go, every other agent follows the existing rule: the product has no name. Use
"the platform" and the code prefix `pf`. **Do not write "Aardvaarkaar" anywhere in the code,
the interface or the documentation, except in this file and its decision entry.** The name is
applied once, by the branding agent, in one pass, which is what keeps the rename small.

## 2. Mission

1. Establish the name Aardvaarkaar: due diligence, exact usage rules, short forms.
2. Design a logo and visual identity that is cool, hip, catchy and **geometrically
   beautiful**, and that works at every size the product needs.
3. Apply the brand to the product in one controlled pass, keeping all the plan's rules.

The agent does not change features, modules, APIs, data or behaviour. It touches only brand
constants, assets, colours that carry brand meaning, copy, and documentation about the brand.

## 3. Name: facts and open questions

- **Exact spelling:** Aardvaarkaar. One word, capital A, no spaces or hyphens. Lowercase
  `aardvaarkaar` in identifiers, URLs and file names. Check the owner's spelling once more at
  the start of the work (the doubled "aa" and the repeated "aar" are easy to mistype).
- **Availability, checked 2026-11-29 from a cloud session (not conclusive):** no package named
  `aardvaarkaar` on npm, crates.io or PyPI; no GitHub repository of that name found by
  search; none of aardvaarkaar.com, .app, .io, .dev or .net resolved in DNS. A missing DNS
  record does not prove a domain is unregistered. The GitHub and Docker Hub account names could
  not be verified from that environment.
- **The agent must still do due diligence:** registered domains (WHOIS or registrar search),
  GitHub organisation and Docker Hub namespace, trademark search in the owner's jurisdiction
  (and a note that it is not legal advice), similar-looking and similar-sounding names in
  software, existing aardvark logos and marks to avoid resembling. Record the results in
  `docs/brand/NAME.md`.
- **Decisions for the owner, with the agent's recommendation each time:** pronunciation (so it
  can be written down), the short form used for icons and tight spaces (for example "Aa"), the
  binary and command name (the current binary is `platform`), whether to rename the code prefix
  `pf` (recommendation: keep `pf` internally unless the owner wants it changed, because it is
  invisible to users and renaming it touches every crate), the container image name and the
  Unraid template name.
- **The earlier rules still apply:** no name of the earlier application or of the product the
  file-processing area takes inspiration from may appear anywhere (README decision D16). The
  brand check stays on and its deny list is not changed by this work.

## 4. Logo: requirements

Direction from the owner: cool, hip, catchy, geometrically beautiful.

**Meaning to draw on (the agent chooses; these are seeds, not a prescription).** An aardvark
has a long tapering snout, tall ears and an arched back, and it digs. The name repeats "aar".
The product installs features only when enabled, so a burrow or arch fits too.

**Geometric discipline (this is what "geometrically beautiful" means here).**

- Built on an explicit grid (for example 24 by 24 units) using only circles, circular arcs and
  straight lines at a small set of angles (for example 0, 30, 45, 60 and 90 degrees).
- Proportions follow stated ratios (for example a golden ratio, or whole-number units), and the
  construction is documented in `docs/brand/LOGO.md` with a construction diagram, so the mark
  can be rebuilt exactly.
- Flat shapes, one weight, no gradients or effects in the primary mark. Negative space does
  real work. Optical corrections are allowed and are recorded.
- Distinct silhouette that reads at 16 pixels and as a single colour.

**Concept directions to explore** (present at least three, in different spirits, then refine
the one the owner picks):

1. **Snout.** An abstract aardvark head in profile from a quarter-circle cranium, a long
   tapering snout and one tall ear.
2. **Double a.** An "aa" monogram built from two arches that also read as ears or a burrow,
   echoing the doubled letters and the repeated "aar".
3. **Burrow.** Concentric arches (a tunnel) with a small snout shape, tying to modules that are
   installed only when needed.

**Deliverables.**

| Deliverable                  | Notes                                                                                                                                                                                                                                                                                |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Symbol, wordmark and lockups | Horizontal and stacked. Wordmark letters converted to outlines. Check the typeface licence (the product already uses the OFL typeface Jost), or draw custom letters from the same geometry.                                                                                          |
| Colour variants              | Full colour, one colour, white on dark, black on light. All within the existing OKLCH tokens and passing the contrast tests (`02-FRONTEND.md` section 5).                                                                                                                            |
| App icon set                 | Favicon (SVG plus 16, 32 and 48 pixel), PWA icons 192 and 512, maskable variant with safe zone, Apple touch icon, and the icon for the Unraid template and container image. Check the current size and format requirements of each platform before exporting; do not rely on memory. |
| Loading and reveal motion    | One reveal of at most 700 ms, runs once, honours reduced motion, built from `transform` and `opacity` only, in the style of the shell's two signature gestures. No looping animation.                                                                                                |
| Social and README banner     | One image at the common sizes.                                                                                                                                                                                                                                                       |
| Brand guide                  | `docs/brand/BRAND.md`: clear space, minimum sizes, misuse examples, colour values, typography, voice (plain short sentences, no em dashes, consistent with the product copy rules), name usage, a one-line description and five tagline options.                                     |
| Brand sheet                  | A single HTML page (like the motion mock) showing everything in both themes at desktop and phone width, with a slow-motion switch for the reveal.                                                                                                                                    |

**Authorship and rights.** All artwork is original and authored as SVG by code. No stock art,
no images from other sources, no generated imagery whose licence is unclear. Record how each
asset was made. The licence of the brand assets is an owner decision (recommendation: keep the
code under GPL-3.0-only and reserve the name and logo, with permission for fair uses such as
linking to the project); the agent writes the options and the owner decides.

## 5. Applying the brand (one pass, after the owner approves the logo)

All of this must be small because the plan centralised naming.

1. Brand constants: `pf_core::wire::brand` and `web/packages/sdk/src/brand.ts`. Follow
   `docs/RENAME.md` (create it if the earlier task did not).
2. Shell: product name and logo in the sidebar, setup and login pages, top bar, About, page
   titles and the empty states that mention the product.
3. PWA: web manifest name, short name, icons, theme colour; service worker cache name.
4. Packaging: binary name (if changed), container image labels, the Unraid template (name,
   icon, overview), release asset names, catalog metadata.
5. Documentation: README, `CLAUDE.md`, `docs/STATUS.md` header, the plan files that say "the
   platform" for the product name. Replace "the platform" with "Aardvaarkaar" only where it
   names the product; leave it where it means the host or the architecture.
6. Tests and checks: update the strings that tests assert on, add a test that the brand
   constants are the only place the name is defined, keep `cargo xtask brand-check` green, and
   run the visual regression for the gallery and the brand sheet in both themes.
7. Third-party notices are unchanged.

## 6. Work order and acceptance

| Step | Work                                                               | Done when                                                                                     |
| ---- | ------------------------------------------------------------------ | --------------------------------------------------------------------------------------------- |
| A    | Name due diligence and usage rules (`docs/brand/NAME.md`)          | The owner has the findings and decisions to make                                              |
| B    | Three logo concepts and the brand sheet draft                      | The owner has chosen one, or asked for changes                                                |
| C    | Refine the chosen mark, wordmark, colours, icon set, reveal motion | Every deliverable in section 4 exists and passes the checks                                   |
| D    | Brand guide (`docs/brand/BRAND.md`, `docs/brand/LOGO.md`)          | Someone else can reproduce the mark from the documents                                        |
| E    | Apply the brand (section 5)                                        | `just verify`, the browser test and the brand check are green; the product shows the new name |
| F    | Owner review on the owner's own server and devices                 | The owner signs off                                                                           |

Rules for the agent: work on a branch named `brand/aardvaarkaar` and open the work for the
owner's review before merging into `dev`; one commit per step; never skip or weaken a test; do
not change feature code; report at the end of each step; at the end of every session update
`docs/STATUS.md`. The owner chooses at steps A, B and F; do not decide for them.

## 7. Kickoff prompt (give it only when the owner says go)

```text
You are the branding agent for this repository. Read CLAUDE.md, docs/STATUS.md, then
docs/platform/10-BRANDING-AGENT.md in full and follow it exactly.

The owner has confirmed the first module is complete, so you may start. The product name is
Aardvaarkaar. Your mission: due diligence on the name, a cool, hip, catchy, geometrically
beautiful logo and identity, then one controlled pass applying the brand. Work in the order
in section 6, on branch brand/aardvaarkaar. Stop for the owner's choice at steps A, B and F.
Do not change features or behaviour. Do not write any name of the earlier application or of
the product the file-processing area takes inspiration from; the brand check stays on.
Author every asset as original SVG by code and document the geometry so it can be rebuilt.
Verify platform requirements for icons and the Unraid template from current sources, not
memory. Update docs/STATUS.md at the end of each session.
```
