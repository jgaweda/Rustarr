/**
 * Focus after navigation (FE 4.2: focus moves to the page <h1>), and roving tabindex for the
 * rail and tab rows (arrow keys move within a row, Tab leaves it).
 */

let pending = false;

/** Ask for focus to move to the page heading once it exists. */
export function requestPageFocus(): void {
	pending = true;
}

/**
 * Move focus to the first <h1> in <main>, if focus was requested. Returns true when done.
 * With `fallback`, focuses <main> itself when there is no heading.
 */
export function focusPageHeading(fallback = false): boolean {
	if (!pending || typeof document === 'undefined') return false;
	const main = document.getElementById('main-content');
	const h1 = main?.querySelector<HTMLElement>('h1');
	const target = h1 ?? (fallback ? main : null);
	if (!target) return false;
	if (!target.hasAttribute('tabindex')) target.setAttribute('tabindex', '-1');
	target.focus({ preventScroll: true });
	pending = false;
	return true;
}

export interface RovingOptions {
	orientation: 'horizontal' | 'vertical';
	/** Items are elements matching this selector inside the node. Default `[data-roving]`. */
	selector?: string;
}

/** Svelte action. The item with aria-current (or the first) is the one Tab reaches. */
export function roving(node: HTMLElement, opts: RovingOptions) {
	let options = opts;
	const items = () => Array.from(node.querySelectorAll<HTMLElement>(options.selector ?? '[data-roving]'));

	function sync() {
		const list = items();
		const active = list.find((el) => el.getAttribute('aria-current') === 'page') ?? list[0];
		for (const el of list) el.tabIndex = el === active ? 0 : -1;
	}

	function onKeydown(e: KeyboardEvent) {
		const list = items();
		const i = list.indexOf(document.activeElement as HTMLElement);
		if (i === -1) return;
		const next = options.orientation === 'horizontal' ? 'ArrowRight' : 'ArrowDown';
		const prev = options.orientation === 'horizontal' ? 'ArrowLeft' : 'ArrowUp';
		let j = -1;
		if (e.key === next) j = (i + 1) % list.length;
		else if (e.key === prev) j = (i - 1 + list.length) % list.length;
		else if (e.key === 'Home') j = 0;
		else if (e.key === 'End') j = list.length - 1;
		if (j === -1) return;
		e.preventDefault();
		for (const el of list) el.tabIndex = -1;
		const target = list[j];
		if (target) {
			target.tabIndex = 0;
			target.focus();
		}
	}

	function onFocusout(e: FocusEvent) {
		if (!node.contains(e.relatedTarget as Node | null)) sync();
	}

	const observer = new MutationObserver(sync);
	observer.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current'] });
	node.addEventListener('keydown', onKeydown);
	node.addEventListener('focusout', onFocusout);
	sync();

	return {
		update(next: RovingOptions) {
			options = next;
			sync();
		},
		destroy() {
			observer.disconnect();
			node.removeEventListener('keydown', onKeydown);
			node.removeEventListener('focusout', onFocusout);
		}
	};
}
