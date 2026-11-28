/**
 * Nav badges (FE 4.2): an entry with `badge_topic` shows a count pill or a tone dot from the
 * latest payload `{ count?, tone }`. The shell follows exactly the badge topics of the
 * visible nav entries.
 */
import { events } from '$lib/api/events';
import type { BadgePayload } from '$lib/api/types';

class Badges {
	byTopic = $state<Record<string, BadgePayload>>({});
}

export const badges = new Badges();

const subs = new Map<string, () => void>();
const TONES = new Set(['neutral', 'info', 'warn', 'error']);

function parse(data: unknown): BadgePayload | null {
	if (!data || typeof data !== 'object') return null;
	const d = data as Record<string, unknown>;
	const tone = typeof d.tone === 'string' && TONES.has(d.tone) ? (d.tone as BadgePayload['tone']) : 'neutral';
	const count = typeof d.count === 'number' && Number.isFinite(d.count) ? d.count : null;
	return { tone, count };
}

export function syncBadgeTopics(topics: Iterable<string>): void {
	const want = new Set(topics);
	for (const [t, off] of subs) {
		if (want.has(t)) continue;
		off();
		subs.delete(t);
		const { [t]: _gone, ...rest } = badges.byTopic;
		badges.byTopic = rest;
	}
	for (const t of want) {
		if (subs.has(t)) continue;
		subs.set(
			t,
			events.on(t, (data) => {
				const b = parse(data);
				if (b) badges.byTopic = { ...badges.byTopic, [t]: b };
			})
		);
	}
}
