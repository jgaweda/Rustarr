import { describe, expect, it } from 'vitest';
import {
	formatBytes,
	formatClock,
	formatDuration,
	formatNumber,
	formatPercent,
	formatRate,
	formatRelative,
	formatTime
} from './format';

const en = 'en-US';

describe('formatBytes', () => {
	it('keeps small values in bytes', () => {
		expect(formatBytes(0, { locale: en })).toBe('0 B');
		expect(formatBytes(1023, { locale: en })).toBe('1,023 B');
	});

	it('scales by 1024 with one digit under 100', () => {
		expect(formatBytes(1536, { locale: en })).toBe('1.5 KB');
		expect(formatBytes(1024 * 1024, { locale: en })).toBe('1 MB');
		expect(formatBytes(500 * 1024 ** 3, { locale: en })).toBe('500 GB');
	});

	it('moves up a unit instead of printing 1024', () => {
		expect(formatBytes(1024 * 1024 - 1, { locale: en })).toBe('1 MB');
	});

	it('supports base 1000 and fixed digits', () => {
		expect(formatBytes(1e12, { locale: en, base: 1000 })).toBe('1 TB');
		expect(formatBytes(1536, { locale: en, fractionDigits: 2 })).toBe('1.5 KB');
	});

	it('handles negatives and non-finite values', () => {
		expect(formatBytes(-2048, { locale: en })).toBe('-2 KB');
		expect(formatBytes(Number.NaN)).toBe('-');
	});

	it('respects the locale', () => {
		expect(formatBytes(1536, { locale: 'de-DE' })).toBe('1,5 KB');
	});
});

describe('formatRate', () => {
	it('formats bytes per second', () => {
		expect(formatRate(2.5 * 1024 * 1024, { locale: en })).toBe('2.5 MB/s');
	});

	it('formats bits per second in base 1000', () => {
		expect(formatRate(2_500_000, { locale: en, bits: true })).toBe('20 Mbit/s');
	});
});

describe('formatDuration', () => {
	it('uses milliseconds under a second', () => {
		expect(formatDuration(350)).toBe('350ms');
		expect(formatDuration(-5)).toBe('0ms');
	});

	it('uses seconds under a minute', () => {
		expect(formatDuration(1500)).toBe('1.5s');
		expect(formatDuration(45_000)).toBe('45s');
	});

	it('shows the two largest units', () => {
		expect(formatDuration(320_000)).toBe('5m 20s');
		expect(formatDuration(3_723_000)).toBe('1h 2m');
		expect(formatDuration(90_061_000)).toBe('1d 1h');
	});

	it('drops a zero second unit', () => {
		expect(formatDuration(3_600_000)).toBe('1h');
		expect(formatDuration(2 * 86_400_000)).toBe('2d');
	});
});

describe('formatClock', () => {
	it('formats minutes and hours', () => {
		expect(formatClock(65_000)).toBe('1:05');
		expect(formatClock(3_723_000)).toBe('1:02:03');
		expect(formatClock(0)).toBe('0:00');
	});
});

describe('formatRelative', () => {
	const now = Date.UTC(2026, 10, 28, 12, 0, 0);

	it('says just now under 45 seconds', () => {
		expect(formatRelative(now - 10_000, { now, locale: en })).toBe('just now');
		expect(formatRelative(now + 10_000, { now, locale: en, justNow: 'now' })).toBe('now');
	});

	it('uses minutes, hours and days', () => {
		expect(formatRelative(now - 5 * 60_000, { now, locale: en })).toBe('5 minutes ago');
		expect(formatRelative(now + 3 * 3_600_000, { now, locale: en })).toBe('in 3 hours');
		expect(formatRelative(now - 24 * 3_600_000, { now, locale: en })).toBe('yesterday');
		expect(formatRelative(now - 3 * 86_400_000, { now, locale: en })).toBe('3 days ago');
	});

	it('uses months and years for long spans', () => {
		expect(formatRelative(now - 60 * 86_400_000, { now, locale: en })).toBe('2 months ago');
		expect(formatRelative(now - 2 * 365 * 86_400_000, { now, locale: en })).toBe('2 years ago');
	});
});

describe('formatNumber and formatPercent', () => {
	it('groups digits', () => {
		expect(formatNumber(12_345, { locale: en })).toBe('12,345');
		expect(formatNumber(1.25, { locale: en, maxFractionDigits: 1 })).toBe('1.3');
	});

	it('formats ratios as percentages', () => {
		expect(formatPercent(0.25, { locale: en })).toBe('25%');
		expect(formatPercent(0.125, { locale: en, fractionDigits: 1 })).toBe('12.5%');
	});
});

describe('formatTime', () => {
	const t = Date.UTC(2026, 10, 28, 14, 5, 9);

	it('honours the hour cycle preference', () => {
		expect(formatTime(t, { locale: en, hourCycle: '24h', timeZone: 'UTC' })).toBe('14:05');
		// Newer ICU puts a narrow no-break space before PM; \s matches it.
		expect(formatTime(t, { locale: en, hourCycle: '12h', timeZone: 'UTC' })).toMatch(/^2:05\sPM$/);
	});
});
