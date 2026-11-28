/**
 * The one fetch client (FE 3.1). Modules reach it through the host object as `api`.
 *
 * - `path` is relative to `/api` (`/shell/manifest`, `/m/demo/summary`). A path that already
 *   starts with `/api/` is used as is.
 * - Every non-GET request sends `X-PF-Request: 1` (the CSRF marker, ARCH 8).
 * - A non-2xx response throws `ApiError` built from the `{ error: { ... } }` envelope.
 * - A 401 calls the unauthorized handler (the shell refetches the manifest and the guard
 *   sends the user to /login), unless `noRedirect` is set.
 */
import type { ApiInit } from '@platform/web-sdk';
import type { ErrorBody } from './generated';

export const CSRF_HEADER = 'X-PF-Request';
export const REQUEST_ID_HEADER = 'x-pf-request-id';

export class ApiError extends Error {
	override readonly name = 'ApiError';
	readonly status: number;
	readonly code: string;
	readonly title: string | null;
	readonly help: string | null;
	readonly chain: string[];
	readonly requestId: string | null;
	readonly details: unknown;

	constructor(status: number, body: Partial<ErrorBody> & { code: string; message: string }) {
		super(body.message);
		this.status = status;
		this.code = body.code;
		this.title = body.title ?? null;
		this.help = body.help ?? null;
		this.chain = Array.isArray(body.chain) ? body.chain : [];
		this.requestId = body.request_id ?? null;
		this.details = body.details ?? {};
	}

	toJSON() {
		return {
			status: this.status,
			code: this.code,
			message: this.message,
			title: this.title,
			help: this.help,
			chain: this.chain,
			request_id: this.requestId,
			details: this.details
		};
	}
}

type FetchFn = (input: string, init: RequestInit) => Promise<Response>;

let fetchImpl: FetchFn = (input, init) => fetch(input, init);
let onUnauthorized: () => void = () => {};
let lastRequestId: string | null = null;

/** Set the fetch implementation and the 401 handler. Called by the shell and by tests. */
export function configureClient(opts: { fetch?: FetchFn; onUnauthorized?: () => void }): void {
	if (opts.fetch) fetchImpl = opts.fetch;
	if (opts.onUnauthorized) onUnauthorized = opts.onUnauthorized;
}

/** The request id of the last response that had one, for error reports. */
export function getLastRequestId(): string | null {
	return lastRequestId;
}

export function buildUrl(path: string, query?: ApiInit['query']): string {
	let url: string;
	if (/^https?:\/\//.test(path) || path === '/api' || path.startsWith('/api/')) url = path;
	else url = `/api${path.startsWith('/') ? path : `/${path}`}`;
	if (query) {
		const qs = new URLSearchParams();
		for (const [k, v] of Object.entries(query)) {
			if (v === null || v === undefined) continue;
			qs.append(k, String(v));
		}
		const s = qs.toString();
		if (s) url += (url.includes('?') ? '&' : '?') + s;
	}
	return url;
}

function isErrorBody(v: unknown): v is ErrorBody {
	return (
		typeof v === 'object' &&
		v !== null &&
		typeof (v as ErrorBody).code === 'string' &&
		typeof (v as ErrorBody).message === 'string'
	);
}

export async function toApiError(res: Response): Promise<ApiError> {
	let body: unknown = null;
	try {
		const text = await res.text();
		body = text ? JSON.parse(text) : null;
	} catch {
		body = null;
	}
	const env = (body as { error?: unknown } | null)?.error;
	const requestId = res.headers.get(REQUEST_ID_HEADER);
	if (isErrorBody(env)) {
		return new ApiError(res.status, { ...env, request_id: env.request_id ?? requestId });
	}
	return new ApiError(res.status, {
		code: `http_${res.status}`,
		message: res.statusText || `The request failed with status ${res.status}.`,
		request_id: requestId
	});
}

export async function api<T = unknown>(path: string, init: ApiInit = {}): Promise<T> {
	const { json, query, noRedirect, headers: rawHeaders, body: rawBody, method: rawMethod, ...rest } = init;
	const method = (rawMethod ?? 'GET').toUpperCase();
	const headers = new Headers(rawHeaders);
	if (!headers.has('Accept')) headers.set('Accept', 'application/json');
	let body: BodyInit | null | undefined = rawBody;
	if (json !== undefined) {
		body = JSON.stringify(json);
		headers.set('Content-Type', 'application/json');
	}
	if (method !== 'GET' && method !== 'HEAD') headers.set(CSRF_HEADER, '1');

	let res: Response;
	try {
		res = await fetchImpl(buildUrl(path, query), {
			...rest,
			method,
			headers,
			body,
			credentials: 'same-origin'
		});
	} catch (e) {
		if ((e as { name?: string })?.name === 'AbortError') throw e;
		throw new ApiError(0, {
			code: 'network_error',
			message: 'The server could not be reached. Check the connection and try again.'
		});
	}

	const rid = res.headers.get(REQUEST_ID_HEADER);
	if (rid) lastRequestId = rid;

	if (res.status === 401 && !noRedirect) onUnauthorized();
	if (!res.ok) throw await toApiError(res);
	if (res.status === 204 || res.status === 205 || method === 'HEAD') return undefined as T;

	const text = await res.text();
	if (!text) return undefined as T;
	const type = res.headers.get('content-type') ?? '';
	if (type.includes('json')) return JSON.parse(text) as T;
	return text as T;
}
