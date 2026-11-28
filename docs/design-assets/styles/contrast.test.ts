import { readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(resolve(process.cwd(), path), 'utf8');
const css = read('src/lib/styles/themes.css');

/** Custom property declarations between `anchor` and the next closing brace. */
function declarationsAfter(anchor: string): Map<string, string> {
	const start = css.indexOf(anchor);
	if (start < 0) throw new Error(`anchor not found in themes.css: ${anchor}`);
	const body = css.slice(start, css.indexOf('}', start));
	const out = new Map<string, string>();
	for (const m of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) out.set(m[1], m[2].trim());
	return out;
}

function get(map: Map<string, string>, key: string): string {
	const value = map.get(key);
	if (!value) throw new Error(`missing ${key}`);
	return value;
}

/** WCAG 2.x relative luminance of a 6-digit hex colour. */
function luminance(hex: string): number {
	const match = /^#([0-9a-f]{6})$/i.exec(hex);
	if (!match) throw new Error(`not a 6-digit hex colour: ${hex}`);
	const n = parseInt(match[1], 16);
	const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((channel) => {
		const s = channel / 255;
		return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.x contrast ratio between two hex colours. */
function contrast(a: string, b: string): number {
	const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
	return (hi + 0.05) / (lo + 0.05);
}

const ANCHORS = {
	light: {
		daisy: "name: 'arr-light';",
		semantic: ":root,\n[data-theme='arr-light'] {",
		highContrast: "@media (prefers-contrast: more) {\n\t:root:not([data-theme='arr-dark']),"
	},
	dark: {
		daisy: "name: 'arr-dark';",
		semantic: "\n[data-theme='arr-dark'] {",
		highContrast: "@media (prefers-contrast: more) {\n\t[data-theme='arr-dark'] {"
	}
} as const;

const MOTION_PRIMARY = { light: '#0a6b76', dark: '#0c7a85' } as const;

const BASES = ['--color-base-100', '--color-base-200', '--color-base-300'] as const;

/** Every daisyUI fill and the text colour that sits on it. */
const FILLS = ['primary', 'secondary', 'accent', 'neutral', 'info', 'success', 'warning', 'error'];

describe.each(['light', 'dark'] as const)('%s theme contrast', (name) => {
	const daisy = () => declarationsAfter(ANCHORS[name].daisy);
	const semantic = () => declarationsAfter(ANCHORS[name].semantic);
	const highContrast = () => declarationsAfter(ANCHORS[name].highContrast);

	it.each(['--label', '--label-2', '--label-3', '--tint'])(
		'%s reads at 4.5:1 or better on every base surface',
		(token) => {
			const text = get(semantic(), token);
			for (const base of BASES) {
				expect(contrast(text, get(daisy(), base)), `${token} on ${base}`).toBeGreaterThanOrEqual(
					4.5
				);
			}
		}
	);

	it.each(['--label-2', '--label-3'])(
		'high-contrast %s reads at 7:1 or better on base-100 and AA on every base',
		(token) => {
			const text = get(highContrast(), token);
			expect(contrast(text, get(daisy(), '--color-base-100'))).toBeGreaterThanOrEqual(7);
			for (const base of BASES) {
				expect(contrast(text, get(daisy(), base)), `${token} on ${base}`).toBeGreaterThanOrEqual(
					4.5
				);
			}
		}
	);

	it('base-content reads at 4.5:1 or better on every base surface', () => {
		const text = get(daisy(), '--color-base-content');
		for (const base of BASES) {
			expect(contrast(text, get(daisy(), base)), base).toBeGreaterThanOrEqual(4.5);
		}
	});

	it.each(['info', 'success', 'warning', 'error'])(
		'%s status text reads at 4.5:1 or better on every base surface',
		(status) => {
			const text = get(daisy(), `--color-${status}`);
			for (const base of BASES) {
				expect(contrast(text, get(daisy(), base)), base).toBeGreaterThanOrEqual(4.5);
			}
		}
	);

	it.each(FILLS)('%s-content reads at 4.5:1 or better on its fill', (fill) => {
		const ratio = contrast(
			get(daisy(), `--color-${fill}-content`),
			get(daisy(), `--color-${fill}`)
		);
		expect(ratio).toBeGreaterThanOrEqual(4.5);
	});

	it('keeps white text readable on primary fills', () => {
		expect(contrast('#ffffff', get(daisy(), '--color-primary'))).toBeGreaterThanOrEqual(4.5);
	});

	it('uses the platform primary', () => {
		expect(get(daisy(), '--color-primary')).toBe(MOTION_PRIMARY[name]);
	});

	it('accent text (tint) reads at 4.5:1 or better where primary as text would not', () => {
		const tint = get(semantic(), '--tint');
		const primary = get(daisy(), '--color-primary');
		for (const base of BASES) {
			const surface = get(daisy(), base);
			expect(contrast(tint, surface), `tint on ${base}`).toBeGreaterThanOrEqual(4.5);
			// Primary is a fill colour. In dark it cannot also be text (3.74:1 on
			// base-100), which is why text uses tint; the scan below enforces it.
			if (name === 'light') {
				expect(contrast(primary, surface), `primary on ${base}`).toBeGreaterThanOrEqual(4.5);
			}
		}
	});
});

describe('Automatic (system) dark mirrors arr-dark', () => {
	const SYSTEM_DARK = '@media (prefers-color-scheme: dark) {\n\t:root:not([data-theme]) {';
	const SYSTEM_DARK_HIGH_CONTRAST =
		'@media (prefers-contrast: more) and (prefers-color-scheme: dark) {\n\t:root:not([data-theme]) {';

	it('the system-dark semantic block equals the arr-dark one', () => {
		const system = declarationsAfter(SYSTEM_DARK);
		expect(system.size).toBeGreaterThan(10);
		expect(Object.fromEntries(system)).toEqual(
			Object.fromEntries(declarationsAfter(ANCHORS.dark.semantic))
		);
	});

	it('the system-dark high-contrast block equals the arr-dark one', () => {
		const system = declarationsAfter(SYSTEM_DARK_HIGH_CONTRAST);
		expect(system.size).toBeGreaterThanOrEqual(4);
		expect(Object.fromEntries(system)).toEqual(
			Object.fromEntries(declarationsAfter(ANCHORS.dark.highContrast))
		);
	});
});

describe('accent text uses tint, not primary', () => {
	/** Every .svelte and non-test .ts file under src/, except generated code. */
	function sources(dir: string): string[] {
		return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
			const path = join(dir, entry.name);
			if (entry.isDirectory()) return entry.name === 'paraglide' ? [] : sources(path);
			return /\.(svelte|ts)$/.test(entry.name) && !entry.name.endsWith('.test.ts') ? [path] : [];
		});
	}

	it('no component colours text with text-primary or link-primary', () => {
		const offenders: string[] = [];
		for (const file of sources(resolve(process.cwd(), 'src'))) {
			read(file)
				.split('\n')
				.forEach((line, index) => {
					if (!/(?<![\w-])(?:[\w-]+:)*(?:text|link)-primary(?![\w-])/.test(line)) return;
					// A loading spinner is a currentColor fill, not text.
					if (line.includes('loading-spinner')) return;
					offenders.push(`${file}:${index + 1}`);
				});
		}
		expect(offenders).toEqual([]);
	});
});

describe('browser chrome colours mirror base-100', () => {
	const light = () => get(declarationsAfter(ANCHORS.light.daisy), '--color-base-100');
	const dark = () => get(declarationsAfter(ANCHORS.dark.daisy), '--color-base-100');

	it.each(['src/app.html', 'static/offline.html'])('%s theme-color metas', (file) => {
		const html = read(file);
		expect(html).toContain(
			`<meta name="theme-color" content="${light()}" media="(prefers-color-scheme: light)" />`
		);
		expect(html).toContain(
			`<meta name="theme-color" content="${dark()}" media="(prefers-color-scheme: dark)" />`
		);
	});

	it('theme store, pre-paint script and manifest', () => {
		expect(read('src/lib/theme.svelte.ts')).toContain(`{ light: '${light()}', dark: '${dark()}' }`);
		expect(read('static/theme-init.js')).toContain(`dark ? '${dark()}' : '${light()}'`);
		const manifest = JSON.parse(read('static/manifest.webmanifest')) as {
			background_color: string;
			theme_color: string;
		};
		expect(manifest.background_color).toBe(light());
		expect(manifest.theme_color).toBe(light());
	});
});
