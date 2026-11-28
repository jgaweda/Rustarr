import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(resolve(process.cwd(), 'src/lib/styles/themes.css'), 'utf8');

/** Declarations (name -> value) of the first rule whose selector line matches exactly. */
function declarations(selector: string, from = 0): Map<string, string> {
	const start = css.indexOf(`${selector} {`, from);
	expect(start, `rule ${selector}`).toBeGreaterThanOrEqual(0);
	const body = css.slice(css.indexOf('{', start) + 1, css.indexOf('}', start));
	const out = new Map<string, string>();
	for (const m of body.matchAll(/(--[\w-]+):\s*([^;]+);/g)) out.set(m[1], m[2].trim());
	return out;
}

describe('themes.css', () => {
	it('keeps the Automatic-dark and explicit-dark token blocks identical', () => {
		const media = css.indexOf('@media (prefers-color-scheme: dark) {');
		const automatic = declarations(':root:not([data-theme])', media);
		const explicit = declarations("[data-theme='arr-dark']");
		expect(automatic.size).toBeGreaterThan(10);
		expect(Object.fromEntries(automatic)).toEqual(Object.fromEntries(explicit));
	});

	it('defines the same semantic tokens for light and dark', () => {
		const light = declarations(":root,\n[data-theme='arr-light']");
		const dark = declarations("[data-theme='arr-dark']");
		expect([...light.keys()].sort()).toEqual([...dark.keys()].sort());
	});

	it('ships exactly the two app themes', () => {
		expect(css).toMatch(/themes:\s*false/);
		const names = [...css.matchAll(/name:\s*'([^']+)'/g)].map((m) => m[1]);
		expect(names).toEqual(['arr-light', 'arr-dark']);
	});
});
