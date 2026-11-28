// Minimal module build (FE 2.1): one ES module `entry.js`, hashed chunks and one style.css
// under assets/. Replace with the shared `vite.module.ts` preset from @platform/web-sdk
// once it exists; this file only exists because the template had no web/ config yet.
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
	plugins: [svelte()],
	build: {
		target: 'es2022',
		outDir: 'dist',
		emptyOutDir: true,
		cssCodeSplit: false,
		lib: {
			entry: 'src/entry.ts',
			formats: ['es'],
			fileName: () => 'entry.js',
			cssFileName: 'style'
		},
		rollupOptions: {
			output: {
				chunkFileNames: 'assets/[name]-[hash].js',
				assetFileNames: 'assets/[name][extname]'
			}
		}
	}
});
