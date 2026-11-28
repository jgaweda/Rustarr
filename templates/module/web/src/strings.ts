// User-facing text of the {{name}} module. Plain short sentences, sentence case.

export const strings = {
	title: '{{name}}',
	subtitle: 'Samples recorded on a fixed interval.',
	total: 'Samples',
	lastMinute: 'Last minute',
	lastSample: 'Last sample',
	never: 'Never',
	emptyTitle: 'No samples yet',
	emptyBody: 'A sample is recorded on every interval. The first one appears soon.',
	stale: (age: string) => `This data is from ${age}. The module may be behind.`,
	staleUnknown: 'This data may be out of date.',
	refreshFailed: 'The latest data could not be loaded. Showing the last known data.',
	reset: 'Reset',
	resetTitle: 'Reset the samples?',
	resetBody: 'Every recorded sample is deleted. This cannot be undone.',
	resetDone: 'The samples were reset.',
	resetFailed: 'The samples could not be reset.',
	widgetError: 'Could not load.',
	widgetEmpty: 'No samples yet'
} as const;
