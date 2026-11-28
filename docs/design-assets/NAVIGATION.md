# Section navigation speed

How switching between Home, Movies, TV Shows, Music, Games and Discover stays responsive, and how it was measured.

## What happens on a click

| Time after click | What the user sees                                                                                                                                                                       | Where                                                |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| next frame       | The clicked sidebar row / tab is selected and the window title area follows (`shellUrl()` reads `navigating.to`).                                                                        | `shell/nav-url.svelte.ts`, `NavItem`, `MobileTabBar` |
| 100 ms           | The destination's skeleton (real title + its grid or shelves, static blocks) covers the old page. Hops that finish sooner (preloaded data) never show it.                                | `shell/route-skeleton.ts`, `RouteSkeleton.svelte`    |
| 150 ms           | A 2.5px progress bar appears at the top, creeps to 90%, completes and fades when the page lands.                                                                                         | `NavigationProgress.svelte`                          |
| data arrives     | The page renders and the skeleton layer is removed in the same update; if a skeleton was shown, the page fades in (160 ms). The old page is only covered, never restyled mid-navigation. | `AppShell.svelte` (`.route-skeleton-layer`)          |

Other page changes (list to detail) use the View Transitions API cross-fade (`#lib/view-transitions.js`). Section switches deliberately do not: snapshotting a full grid page delayed content by 0.3 to 0.7s under a 4x CPU throttle.

Under `prefers-reduced-motion`, nothing fades or moves; the bar is static.

## Making the data arrive sooner

- **Preloading.** `<body data-sveltekit-preload-data="hover">` starts the page data request when the pointer rests on a link (touchstart on phones). The shell also preloads the code of every section route once the app is idle (`preloadCode`), so the first click only waits for data.
- **Compact list payloads.** The Movies and TV loaders return `compactRows(list, { omit })`. Server-side it is an ordinary array (callers and tests see the same objects); the `transport` hook in `src/hooks.ts` sends it as columns (keys once, then value arrays) and drops fields the list UI never reads (`overview`, `backdropPath`, `genres`, `runtime`, `path`, `rootFolderPath`, `rootFolderMediaType`). Movies page data for 3,000 movies: **2.69 MB to 1.16 MB** uncompressed; TV (300 series): **223 KB to 60 KB**.
- **Streaming.** Discover returns its six TMDB rows as one promise; the header, filters and row skeletons render immediately. Home already streamed each shelf.
- **Layout loads.** The root and section layout loads read only `locals` (no `url`, `params` or `depends`), so SvelteKit does not re-run them on section switches; nothing calls `invalidateAll` on navigation.

Not done: a client-side stale-while-revalidate cache of section data. With server `load` functions SvelteKit always refetches a route's data on navigation, and the library has no reliable change signal for a server-side list cache (imports, scans and many API endpoints write without one), so a cache would risk showing stale libraries. The compact payloads and hover preloading address the same delay without that risk.

## Measurements

Production build (`vite build` + `node build`), 3,000 movies, 300 series / 19,500 episodes, 40 artists / 200 albums / 2,000 tracks, 1,500 games, synthetic TMDB. Chrome at 1280x800 with **4x CPU throttle and Fast 4G** (9 Mbps down, 1.5 Mbps up, 60 ms latency). Sequence Home -> Movies -> TV -> Music -> Games -> Discover -> Home, clicking the sidebar; three runs, median. "First change" = first frame after the click in which the DOM changed; "content" = first frame with the destination's real content and no skeleton.

| Section  | First change before | First change after | Content before | Content after | Page data before | Page data after |
| -------- | ------------------: | -----------------: | -------------: | ------------: | ---------------: | --------------: |
| Movies   |             1746 ms |              77 ms |        1746 ms |       1545 ms |          2.69 MB |         1.16 MB |
| TV Shows |              848 ms |              78 ms |         835 ms |        616 ms |           223 KB |           60 KB |
| Music    |              937 ms |              54 ms |         935 ms |        778 ms |            10 KB |           10 KB |
| Games    |              360 ms |              89 ms |         360 ms |        708 ms |            26 KB |           26 KB |
| Discover |             1350 ms |             116 ms |        1350 ms |        992 ms |         streamed |        streamed |
| Home     |              884 ms |              67 ms |         884 ms |        443 ms |         streamed |        streamed |

Before, nothing on screen changed until the destination had fully loaded ("first change" = "content"). After, the click is acknowledged in 54 to 116 ms everywhere. Content arrives sooner for every section except Games, whose page is small and was already fast (360 ms): there the extra shell work during the navigation (selection, progress bar, fade) costs about 0.3 s under a 4x CPU throttle. The host was shared with other heavy jobs, so single runs vary by up to 2x; the first run of each set was the slowest.

### Games follow-up

Games was the one section whose content arrived later after the first version (360 to 708 ms). Isolating each part with runtime switches (Music to Games, 5 to 7 runs each, same throttling) showed three costs of roughly 90 to 110 ms each: hiding the old page with `display:none` and mounting the skeleton in its place, inserting the progress bar element mid-navigation, and fading all of `<main>` on every section switch. The fix covers the old page with the skeleton layer instead of hiding it, keeps the progress bar mounted (opacity 0, its own compositor layer), and fades only the page wrapper and only when a skeleton was actually shown. Medians afterwards: 444 ms (before the navigation work: 325 ms in the same session; the host load average was 12 to 13 on 4 cores, so single runs ranged from 270 to 1,000 ms).
