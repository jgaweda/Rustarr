// Fixture-backed handlers for tests and standalone development (FE 2.4). Keys are
// "<METHOD> <path>" with the path relative to /api, as @platform/web-sdk/testing expects.
//
//   const fake = installFakeHost({ handlers: handlers() });
//   fake.emit(TOPIC_SUMMARY, sampleSummary);
import type { MockHandlers } from '@platform/web-sdk/testing';
import type { Summary } from '../generated/Summary';

export const sampleSummary: Summary = {
	total: 42,
	last_at: 1_764_331_200_000,
	last_minute: 12
};

export interface MockState {
	summary: Summary | null;
	updatedAt: number | null;
	stale: boolean;
}

export function handlers(
	state: MockState = { summary: sampleSummary, updatedAt: 1_764_331_200_000, stale: false }
): MockHandlers {
	return {
		'GET /m/{{id}}/summary': () => ({
			data: state.summary,
			updated_at: state.updatedAt,
			stale: state.stale
		}),
		'POST /m/{{id}}/reset': () => {
			state.summary = { total: 0, last_at: null, last_minute: 0 };
			return undefined;
		}
	};
}
