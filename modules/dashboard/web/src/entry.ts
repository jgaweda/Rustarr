// The dashboard module's web entry (FE 2.1). The Home page only; the dashboard has no
// widgets of its own (it mounts every other module's widgets).
import { definePage, type ModuleEntry } from '@platform/web-sdk';

export default {
	webApi: 1,
	pages: {
		home: () => import('./pages/HomePage.svelte').then((m) => definePage(m.default))
	},
	widgets: {}
} satisfies ModuleEntry;
