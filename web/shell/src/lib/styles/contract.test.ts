/**
 * The web_api 1.0 CSS contract: every token a module may read is defined by the shell.
 * (P1.2 asks for the full contrast, fonts and themes tests on top of this one.)
 */
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const read = (p: string) => readFileSync(here(p), 'utf8');

const tokens = read('./tokens.css');
const themes = read('./themes.css');
const contract = read('../../../../packages/sdk/styles/contract.css');
const colors = read('../../../../packages/sdk/styles/colors.css');

function declared(css: string): Set<string> {
	const out = new Set<string>();
	for (const m of css.matchAll(/(--[a-z0-9-]+)\s*:/gi)) out.add(m[1]!);
	return out;
}

/** The declarations inside the first block whose selector list matches `selector`. */
function block(css: string, selector: RegExp): string {
	const m = selector.exec(css);
	if (!m) return '';
	const start = css.indexOf('{', m.index);
	const end = css.indexOf('}', start);
	return css.slice(start + 1, end);
}

describe('css contract', () => {
	it('every theme key in the sdk contract is defined by the shell tokens', () => {
		const shell = declared(tokens);
		const missing = [...declared(contract)]
			.filter((k) => !k.startsWith('--color-'))
			// The contract keeps placeholder font stacks; the names must still exist.
			.filter((k) => !shell.has(k));
		expect(missing).toEqual([]);
	});

	it('every colour utility reads a token defined in both themes', () => {
		const dark = declared(block(themes, /:root,\s*:root\[data-theme='dark'\]/));
		const light = declared(block(themes, /:root\[data-theme='light'\],/));
		const derived = declared(block(themes, /:root,\s*\[data-theme\]\s*\{/));
		const refs = [...colors.matchAll(/var\((--[a-z0-9-]+)\)/g)].map((m) => m[1]!);
		expect(refs.length).toBeGreaterThan(10);
		for (const r of refs) {
			const ok = (dark.has(r) && light.has(r)) || derived.has(r);
			expect(ok, `${r} is not defined in both themes`).toBe(true);
		}
	});

	it('dark and light define the same base tokens', () => {
		const dark = [...declared(block(themes, /:root,\s*:root\[data-theme='dark'\]/))].sort();
		const light = [...declared(block(themes, /:root\[data-theme='light'\],/))].sort();
		expect(light).toEqual(dark);
	});
});
