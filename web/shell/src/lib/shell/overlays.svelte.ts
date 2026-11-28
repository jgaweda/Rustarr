/**
 * Shell overlays reached through the host object: toasts and the confirm dialog. One place,
 * so stacking and focus are managed once (FE 2.2).
 */
import type { ConfirmOptions, ToastInput, ToastTone } from '@platform/web-sdk';

export interface ToastItem {
	id: number;
	message: string;
	title: string | null;
	tone: ToastTone;
}

interface ConfirmRequest {
	opts: ConfirmOptions;
	resolve: (ok: boolean) => void;
}

class Overlays {
	toasts = $state<ToastItem[]>([]);
	confirm = $state<ConfirmRequest | null>(null);
}

export const overlays = new Overlays();

let nextId = 1;
const MAX_TOASTS = 4;
const queue: ConfirmRequest[] = [];

export function toast(input: ToastInput | string): void {
	const t = typeof input === 'string' ? { message: input } : input;
	const item: ToastItem = {
		id: nextId++,
		message: t.message,
		title: t.title ?? null,
		tone: t.tone ?? 'neutral'
	};
	overlays.toasts = [...overlays.toasts, item].slice(-MAX_TOASTS);
	const timeout = t.timeoutMs ?? (item.tone === 'error' ? 8000 : 5000);
	if (timeout > 0) setTimeout(() => dismissToast(item.id), timeout);
}

export function dismissToast(id: number): void {
	overlays.toasts = overlays.toasts.filter((t) => t.id !== id);
}

function showNext() {
	if (overlays.confirm || queue.length === 0) return;
	overlays.confirm = queue.shift() ?? null;
}

export function confirm(opts: ConfirmOptions): Promise<boolean> {
	return new Promise<boolean>((resolve) => {
		queue.push({ opts, resolve });
		showNext();
	});
}

/** Called by ConfirmHost when the dialog closes. */
export function settleConfirm(ok: boolean): void {
	const current = overlays.confirm;
	if (!current) return;
	overlays.confirm = null;
	current.resolve(ok);
	queueMicrotask(showNext);
}
