/**
 * Clicking a space goes to the last section the user visited in it during this session, or
 * to its first section (FE 4.2).
 */
import { STORAGE_PREFIX } from '@platform/web-sdk/brand';
import type { NavSpace } from './nav';

const key = (space: string) => `${STORAGE_PREFIX}nav.last.${space}`;

export function rememberSection(space: string, path: string): void {
	try {
		sessionStorage.setItem(key(space), path);
	} catch {
		// Storage blocked: spaces open their first section.
	}
}

export function spaceHref(space: NavSpace): string {
	const first = space.sections[0]?.path ?? '/';
	let last: string | null = null;
	try {
		last = typeof sessionStorage === 'undefined' ? null : sessionStorage.getItem(key(space.id));
	} catch {
		last = null;
	}
	// Only go back to a section that is still in the space.
	const remembered = last;
	if (remembered && space.sections.some((s) => remembered === s.path || remembered.startsWith(`${s.path}/`))) {
		return remembered;
	}
	return first;
}
