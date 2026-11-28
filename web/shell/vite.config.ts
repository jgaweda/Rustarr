import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';

const HOST = process.env.PF_DEV_HOST ?? 'http://localhost:8484';

export default defineConfig({
	plugins: [tailwindcss(), sveltekit()],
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
