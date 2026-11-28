/**
 * Error codes in the browser (ARCH section 17.4). The shell uses `WEB-<AREA>-<NNN>`, a module
 * bundle uses `<MODULE>W-<AREA>-<NNN>`. An error that came from the server keeps the server's
 * code and chain; the UI never invents a new code for it.
 */

/** The shape every error shown in the UI is read through. */
export interface ErrorInfo {
	code: string;
	message: string;
	title: string | null;
	help: string | null;
	chain: string[];
	requestId: string | null;
	status: number | null;
}

export interface ErrorDef {
	code: string;
	title: string;
	help?: string;
}

/** A client-side error with a catalogue code. */
export class PfWebError extends Error {
	readonly code: string;
	readonly title: string;
	readonly help: string | null;
	readonly fields: Record<string, unknown>;

	constructor(def: ErrorDef, detail?: string, fields: Record<string, unknown> = {}, cause?: unknown) {
		super(detail ?? def.title, cause === undefined ? undefined : { cause });
		this.name = 'PfWebError';
		this.code = def.code;
		this.title = def.title;
		this.help = def.help ?? null;
		this.fields = fields;
	}
}

/** Declare a set of codes. Keys are for code, values are shown to the user. */
export function defineErrors<T extends Record<string, ErrorDef>>(defs: T): T {
	return defs;
}

export function pfError(
	def: ErrorDef,
	detail?: string,
	fields?: Record<string, unknown>,
	cause?: unknown
): PfWebError {
	return new PfWebError(def, detail, fields, cause);
}

/**
 * True for the shell's `ApiError`. Checked by shape, not `instanceof`, because a module bundle
 * and the shell do not share classes.
 */
export function isApiError(
	e: unknown
): e is { status: number; code: string; message: string; requestId: string | null } {
	return (
		typeof e === 'object' &&
		e !== null &&
		(e as { name?: unknown }).name === 'ApiError' &&
		typeof (e as { status?: unknown }).status === 'number' &&
		typeof (e as { code?: unknown }).code === 'string'
	);
}

function str(v: unknown): string | null {
	return typeof v === 'string' && v.length > 0 ? v : null;
}

/** Read any thrown value into the fields the error UI shows. */
export function errorInfo(e: unknown): ErrorInfo {
	if (typeof e === 'object' && e !== null) {
		const o = e as Record<string, unknown>;
		const chain = Array.isArray(o.chain) ? o.chain.filter((c): c is string => typeof c === 'string') : [];
		return {
			code: str(o.code) ?? 'unknown',
			message: str(o.message) ?? 'Something went wrong.',
			title: str(o.title),
			help: str(o.help),
			chain,
			requestId: str(o.requestId) ?? str(o.request_id),
			status: typeof o.status === 'number' ? o.status : null
		};
	}
	return {
		code: 'unknown',
		message: typeof e === 'string' && e ? e : 'Something went wrong.',
		title: null,
		help: null,
		chain: [],
		requestId: null,
		status: null
	};
}
