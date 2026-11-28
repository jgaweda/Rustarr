/**
 * Formatters for numbers, bytes, rates, durations and times (FE section 10). Every value the
 * UI shows goes through here, so locale and the 12/24 hour preference apply in one place.
 *
 * `locale` defaults to the browser locale (`undefined` lets Intl decide). Tests pass it.
 */

export type Locale = string | string[] | undefined;

const nfCache = new Map<string, Intl.NumberFormat>();

function nf(locale: Locale, options: Intl.NumberFormatOptions): Intl.NumberFormat {
	const key = JSON.stringify([locale ?? null, options]);
	let f = nfCache.get(key);
	if (!f) {
		f = new Intl.NumberFormat(locale, options);
		nfCache.set(key, f);
	}
	return f;
}

/** A plain number with grouping, for example `12,345`. */
export function formatNumber(value: number, opts: { locale?: Locale; maxFractionDigits?: number } = {}): string {
	if (!Number.isFinite(value)) return '-';
	return nf(opts.locale, { maximumFractionDigits: opts.maxFractionDigits ?? 0 }).format(value);
}

/** A ratio 0..1 as a percentage, for example `0.425` to `43%` or `42.5%` with 1 digit. */
export function formatPercent(ratio: number, opts: { locale?: Locale; fractionDigits?: number } = {}): string {
	if (!Number.isFinite(ratio)) return '-';
	const digits = opts.fractionDigits ?? 0;
	return nf(opts.locale, {
		style: 'percent',
		minimumFractionDigits: 0,
		maximumFractionDigits: digits
	}).format(ratio);
}

const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB', 'EB'] as const;
const BIT_UNITS = ['bit', 'kbit', 'Mbit', 'Gbit', 'Tbit', 'Pbit', 'Ebit'] as const;

export interface BytesOptions {
	locale?: Locale;
	/** 1024 (default) or 1000. */
	base?: 1000 | 1024;
	/** Fixed number of fraction digits. Default: 1 under 100, 0 from 100. */
	fractionDigits?: number;
}

function scaled(value: number, base: number, units: readonly string[], opts: BytesOptions): string {
	if (!Number.isFinite(value)) return '-';
	const sign = value < 0 ? -1 : 1;
	let v = Math.abs(value);
	let i = 0;
	while (v >= base && i < units.length - 1) {
		v /= base;
		i++;
	}
	// 1023.96 KB would print as "1024 KB"; move up a unit instead.
	if (i < units.length - 1 && i > 0 && Math.round(v) >= base) {
		v /= base;
		i++;
	}
	const digits = opts.fractionDigits ?? (i === 0 ? 0 : v < 100 ? 1 : 0);
	const text = nf(opts.locale, { minimumFractionDigits: 0, maximumFractionDigits: digits }).format(sign * v);
	return `${text} ${units[i]}`;
}

/** Bytes, for example `1536` to `1.5 KB`. */
export function formatBytes(bytes: number, opts: BytesOptions = {}): string {
	return scaled(bytes, opts.base ?? 1024, BYTE_UNITS, opts);
}

/** A transfer rate in bytes per second, for example `2.5 MB/s`. `bits: true` gives `20 Mbit/s`. */
export function formatRate(bytesPerSecond: number, opts: BytesOptions & { bits?: boolean } = {}): string {
	if (opts.bits) {
		return `${scaled(bytesPerSecond * 8, opts.base ?? 1000, BIT_UNITS, opts)}/s`;
	}
	return `${formatBytes(bytesPerSecond, opts)}/s`;
}

const SECOND = 1000;
const MINUTE = 60 * SECOND;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/**
 * A duration in milliseconds, compact, the two largest units: `350ms`, `45s`, `5m 20s`,
 * `1h 2m`, `3d 4h`. Negative values are treated as zero.
 */
export function formatDuration(ms: number): string {
	if (!Number.isFinite(ms)) return '-';
	const v = Math.max(0, Math.round(ms));
	if (v < SECOND) return `${v}ms`;
	if (v < MINUTE) {
		const s = v / SECOND;
		return s < 10 && v % SECOND !== 0 ? `${Math.floor(s * 10) / 10}s` : `${Math.floor(s)}s`;
	}
	const parts: Array<[number, string]> = [
		[Math.floor(v / DAY), 'd'],
		[Math.floor((v % DAY) / HOUR), 'h'],
		[Math.floor((v % HOUR) / MINUTE), 'm'],
		[Math.floor((v % MINUTE) / SECOND), 's']
	];
	const first = parts.findIndex(([n]) => n > 0);
	const [a, b] = [parts[first], parts[first + 1]];
	if (!a) return '0s';
	if (!b || b[0] === 0) return `${a[0]}${a[1]}`;
	return `${a[0]}${a[1]} ${b[0]}${b[1]}`;
}

/** A duration as a clock, for example `65000` to `1:05` and `3723000` to `1:02:03`. */
export function formatClock(ms: number): string {
	if (!Number.isFinite(ms)) return '-';
	const total = Math.max(0, Math.floor(ms / SECOND));
	const h = Math.floor(total / 3600);
	const m = Math.floor((total % 3600) / 60);
	const s = total % 60;
	const ss = String(s).padStart(2, '0');
	if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${ss}`;
	return `${m}:${ss}`;
}

const rtfCache = new Map<string, Intl.RelativeTimeFormat>();

function rtf(locale: Locale): Intl.RelativeTimeFormat {
	const key = JSON.stringify(locale ?? null);
	let f = rtfCache.get(key);
	if (!f) {
		f = new Intl.RelativeTimeFormat(locale, { numeric: 'auto', style: 'long' });
		rtfCache.set(key, f);
	}
	return f;
}

export interface RelativeOptions {
	locale?: Locale;
	/** Reference time in Unix ms. Default `Date.now()`. */
	now?: number;
	/** Shown for differences under 45 seconds. Default `just now`. */
	justNow?: string;
}

/**
 * A Unix ms time relative to now: `just now`, `5 minutes ago`, `in 3 hours`, `yesterday`.
 */
export function formatRelative(time: number, opts: RelativeOptions = {}): string {
	if (!Number.isFinite(time)) return '-';
	const now = opts.now ?? Date.now();
	const diff = time - now;
	const abs = Math.abs(diff);
	if (abs < 45 * SECOND) return opts.justNow ?? 'just now';
	const f = rtf(opts.locale);
	if (abs < 45 * MINUTE) return f.format(Math.round(diff / MINUTE), 'minute');
	if (abs < 22 * HOUR) return f.format(Math.round(diff / HOUR), 'hour');
	if (abs < 26 * DAY) return f.format(Math.round(diff / DAY), 'day');
	if (abs < 320 * DAY) return f.format(Math.round(diff / (30 * DAY)), 'month');
	return f.format(Math.round(diff / (365 * DAY)), 'year');
}

export type HourCycle = 'auto' | '12h' | '24h';

/** A Unix ms time of day, honouring the 12/24 hour preference. */
export function formatTime(
	time: number,
	opts: { locale?: Locale; hourCycle?: HourCycle; seconds?: boolean; timeZone?: string } = {}
): string {
	if (!Number.isFinite(time)) return '-';
	const hour12 = opts.hourCycle === '12h' ? true : opts.hourCycle === '24h' ? false : undefined;
	return new Intl.DateTimeFormat(opts.locale, {
		hour: 'numeric',
		minute: '2-digit',
		second: opts.seconds ? '2-digit' : undefined,
		hour12,
		timeZone: opts.timeZone
	}).format(time);
}

/** A Unix ms date and time, for example `Nov 28, 2026, 14:05`. */
export function formatDateTime(
	time: number,
	opts: { locale?: Locale; hourCycle?: HourCycle; timeZone?: string } = {}
): string {
	if (!Number.isFinite(time)) return '-';
	const hour12 = opts.hourCycle === '12h' ? true : opts.hourCycle === '24h' ? false : undefined;
	return new Intl.DateTimeFormat(opts.locale, {
		dateStyle: 'medium',
		timeStyle: 'short',
		hour12,
		timeZone: opts.timeZone
	}).format(time);
}
