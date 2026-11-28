// The module's web entry (web_api 1.x). Built to entry.js; the shell imports it from
// /m/{{id}}/<version>/entry.js only while the module is installed.
//
// Keys must match the Rust side (src/module.rs): RouteSpec.page `main`, widget `{{id}}.summary`.
import { definePage, defineWidget, type ModuleEntry } from '@platform/web-sdk';
import './app.css';

export default {
	webApi: 1,
	pages: {
		main: () => import('./pages/MainPage.svelte').then((m) => definePage(m.default))
	},
	widgets: {
		summary: () => import('./widgets/SummaryWidget.svelte').then((m) => defineWidget(m.default))
	}
} satisfies ModuleEntry;
