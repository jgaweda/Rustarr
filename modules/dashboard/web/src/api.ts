// Typed calls to /api/m/dashboard/... through the shell's client (FE 3.1). `host().api`
// prefixes /api, parses the error envelope and throws on non-2xx.
import { host } from '@platform/web-sdk';
import type { LayoutItem, LayoutResponse, WidgetList } from './types';

const base = '/m/dashboard';

export function getLayout(): Promise<LayoutResponse> {
	return host().api<LayoutResponse>(`${base}/layout`);
}

export function saveLayout(items: LayoutItem[]): Promise<LayoutResponse> {
	return host().api<LayoutResponse>(`${base}/layout`, {
		method: 'PUT',
		headers: { 'content-type': 'application/json' },
		body: JSON.stringify({ items })
	});
}

/** 204; the caller reloads the layout to get the default. */
export async function resetLayout(): Promise<void> {
	await host().api<unknown>(`${base}/layout/reset`, { method: 'POST' });
}

export function listWidgets(): Promise<WidgetList> {
	return host().api<WidgetList>(`${base}/widgets`);
}
