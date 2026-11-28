import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { defineConfig } from 'vitest/config';

const HOST = process.env.PF_DEV_HOST ?? 'http://localhost:8484';

export default defineConfig({
	plugins: [tailwindcss(), sveltekit({
			alias: { '$lib': 'src/lib' },
				// A static SPA: every URL that is not a file falls back to index.html, which the host
				// serves for any GET outside /api, /m and /healthz (ARCH section 10).
				adapter: adapter({
					pages: 'build',
					assets: 'build',
					fallback: 'index.html',
					precompress: true,
					strict: true
				}),
				// The host sends a strict CSP header. This adds hashes for SvelteKit's inline boot
				// script to the fallback page; see web/README.md and the host CSP note.
				csp: {
					mode: 'hash',
					directives: {
						'default-src': ['self'],
						'script-src': ['self'],
						'style-src': ['self', 'unsafe-inline'],
						'img-src': ['self', 'data:', 'blob:', 'https:'],
						'connect-src': ['self']
					}
				}
		})],
	server: {
		port: 5173,
		strictPort: true,
		// Regex keys: a plain '/m' prefix would also catch SPA paths such as /media/plex.
		proxy: {
			'^/api/': { target: HOST, changeOrigin: false },
			'^/m/': { target: HOST, changeOrigin: false },
			'^/healthz$': { target: HOST, changeOrigin: false }
		}
	},
	test: {
		include: ['src/**/*.test.ts'],
		environment: 'node'
	}
});
