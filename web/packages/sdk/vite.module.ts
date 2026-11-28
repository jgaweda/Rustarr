/**
 * The shared Vite preset for module web packages (FE 2.1 build rules).
 *
 *   // modules/<id>/web/vite.config.ts
 *   import { defineConfig } from 'vite';
 *   import { moduleConfig } from '@platform/web-sdk/vite';
 *   export default defineConfig(moduleConfig());
 *
 * Output in `dist/`, copied by `cargo xtask pack` into the pack's `web/` directory and served
 * by the host at `/m/<id>/<version>/`:
 *
 *   entry.js                stable name, the module's ModuleEntry as the default export
 *   assets/<name>-<hash>.js lazy page and widget chunks
 *   assets/style.css        every style of the module in one file
 *
 * Each module bundles its own Svelte runtime and its own copy of the @platform/ui components
 * it uses. Nothing is shared with the shell at the JavaScript level.
 */
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import type { PluginOption, UserConfig } from 'vite';

export interface ModuleConfigOptions {
	/** Module entry, relative to the package root. Default `src/entry.ts`. */
	entry?: string;
	/** Output directory. Default `dist`. */
	outDir?: string;
	/** Extra Vite plugins, added after Tailwind and Svelte. */
	plugins?: PluginOption[];
	/** Host to proxy `/api` to in `vite dev`. Default http://localhost:8484. */
	devHost?: string;
}

export function moduleConfig(opts: ModuleConfigOptions = {}): UserConfig {
	const entry = opts.entry ?? 'src/entry.ts';
	const devHost = opts.devHost ?? 'http://localhost:8484';
	return {
		// Relative base: chunk and asset URLs resolve against entry.js, wherever the host serves it.
		base: './',
		plugins: [tailwindcss(), svelte(), ...(opts.plugins ?? [])],
		build: {
			outDir: opts.outDir ?? 'dist',
			emptyOutDir: true,
			target: 'es2022',
			// One stylesheet for the whole module, so the shell adds a single <link>.
			cssCodeSplit: false,
			// The shell decides when to preload. No polyfill, no injected preload helper for CSS.
			modulePreload: false,
			assetsInlineLimit: 0,
			sourcemap: true,
			rollupOptions: {
				input: { entry },
				// Keep the default export of entry.js.
				preserveEntrySignatures: 'strict',
				output: {
					format: 'es',
					entryFileNames: 'entry.js',
					chunkFileNames: 'assets/[name]-[hash].js',
					assetFileNames: (info) => {
						const legacy = (info as { name?: string }).name;
						const names = info.names ?? (legacy ? [legacy] : []);
						if (names.some((n) => n.endsWith('.css'))) return 'assets/style.css';
						return 'assets/[name]-[hash][extname]';
					}
				}
			}
		},
		server: {
			proxy: {
				'^/api/': { target: devHost, changeOrigin: false, ws: false }
			}
		}
	};
}
