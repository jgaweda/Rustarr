import { existsSync, readFileSync, statSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = (path: string) => resolve(process.cwd(), path);
const read = (path: string) => readFileSync(root(path), 'utf8');

const FILES = [
	'jost-latin-wght-normal.woff2',
	'jost-latin-ext-wght-normal.woff2',
	'jost-cyrillic-wght-normal.woff2'
];
const FONTS_IMPORT = "@import '../lib/styles/fonts.css';";

describe('display font', () => {
	it.each(FILES)('%s is vendored and under 30 kB', (file) => {
		const path = root(`src/lib/assets/fonts/${file}`);
		expect(existsSync(path), path).toBe(true);
		expect(statSync(path).size).toBeLessThan(30_000);
	});

	it('ships the licence next to the files', () => {
		expect(read('src/lib/assets/fonts/OFL.txt')).toContain('SIL Open Font License');
	});

	it('ships the licence with the build (static/ ends up in the image)', () => {
		expect(read('static/fonts/OFL.txt')).toBe(read('src/lib/assets/fonts/OFL.txt'));
	});

	it('fonts.css declares three swap faces that point at the vendored files', () => {
		const css = read('src/lib/styles/fonts.css');
		expect(css.match(/@font-face/g)).toHaveLength(4);
		expect(css.match(/font-display:\s*swap/g)).toHaveLength(3);
		expect(css.match(/font-family:\s*'Jost Variable'/g)).toHaveLength(3);
		for (const file of FILES) expect(css).toContain(`../assets/fonts/${file}`);
	});

	it('the display stack is Jost, its metric-matched fallback, then the system stack', () => {
		const tokens = read('src/lib/styles/tokens.css');
		expect(tokens).toMatch(/--font-display:\s*'Jost Variable',\s*'Jost Fallback',\s*-apple-system/);
	});

	it('the fallback face is a local font with Jost metrics', () => {
		const css = read('src/lib/styles/fonts.css');
		const start = css.indexOf("font-family: 'Jost Fallback'");
		expect(start).toBeGreaterThan(0);
		const face = css.slice(start, css.indexOf('}', start));
		expect(face).toMatch(/src:\s*local\('Arial'\)/);
		expect(face).not.toContain('url(');
		for (const descriptor of ['size-adjust', 'ascent-override', 'descent-override'])
			expect(face).toMatch(new RegExp(`${descriptor}:\\s*[\\d.]+%`));
	});

	it('layout.css imports fonts.css after tailwindcss and before tokens.css', () => {
		const layout = read('src/routes/layout.css');
		const at = layout.indexOf(FONTS_IMPORT);
		expect(at).toBeGreaterThan(layout.indexOf("@import 'tailwindcss';"));
		expect(at).toBeLessThan(layout.indexOf("@import '../lib/styles/tokens.css';"));
	});

	it('the root layout preloads latin, cyrillic only in Russian, and nothing on focused pages', () => {
		const layout = read('src/routes/+layout.svelte');
		expect(layout).toContain("jost-latin-wght-normal.woff2?url'");
		expect(layout).toContain("jost-cyrillic-wght-normal.woff2?url'");
		expect(layout).not.toContain('jost-latin-ext');
		const head = layout.slice(layout.indexOf('<svelte:head>'), layout.indexOf('</svelte:head>'));
		const focused = head.indexOf('{#if !useFocusedLayout}');
		const latin = head.indexOf('href={jostLatinUrl}');
		const russian = head.indexOf("{#if getLocale() === 'ru'}");
		const cyrillic = head.indexOf('href={jostCyrillicUrl}');
		expect(focused).toBeGreaterThan(0);
		expect(latin).toBeGreaterThan(focused);
		expect(russian).toBeGreaterThan(focused);
		expect(cyrillic).toBeGreaterThan(russian);
		expect(head.match(/rel="preload"/g)).toHaveLength(2);
		expect(head.match(/crossorigin="anonymous"/g)).toHaveLength(2);
	});

	it('mid-size titles that grow into a display size take weight 600', () => {
		const base = read('src/lib/styles/base.css');
		expect(base).toMatch(
			/\.text-title-2:is\([\s\S]*?\):not\(\.font-bold\)\s*\{\s*font-weight:\s*600;/
		);
	});

	it('the server does not let SvelteKit preload every font subset', () => {
		expect(read('src/hooks.server.ts')).toContain("type !== 'font'");
	});
});
