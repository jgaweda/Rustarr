/** Error codes raised by the shell itself (`WEB-<AREA>-<NNN>`, ARCH 17.4). */
import { defineErrors } from '@platform/web-sdk';

export const CODES = defineErrors({
	LOAD_IMPORT: {
		code: 'WEB-LOAD-001',
		title: 'The module could not be loaded',
		help: 'The module bundle did not download or did not run. Try again. If it keeps failing, restart the module in Settings, Modules.'
	},
	LOAD_WEB_API: {
		code: 'WEB-LOAD-002',
		title: 'This module does not fit this version',
		help: 'The module was built for a different version of the browser contract. Update the module or the platform.'
	},
	LOAD_PAGE_MISSING: {
		code: 'WEB-LOAD-003',
		title: 'The module has no such page',
		help: 'The module lists this page in its routes but its bundle does not provide it.'
	},
	LOAD_MOUNT: {
		code: 'WEB-LOAD-004',
		title: 'The page failed to start',
		help: 'The module page threw an error while it was being shown.'
	},
	LOAD_NO_BUNDLE: {
		code: 'WEB-LOAD-005',
		title: 'This module has no pages',
		help: 'The module is installed but ships no web bundle.'
	},
	WIDGET_UNKNOWN: {
		code: 'WEB-WIDGET-001',
		title: 'Unknown widget',
		help: 'No installed module provides this widget.'
	},
	WIDGET_MISSING: {
		code: 'WEB-WIDGET-002',
		title: 'The module has no such widget',
		help: 'The module lists this widget but its bundle does not provide it.'
	},
	WIDGET_FORBIDDEN: {
		code: 'WEB-WIDGET-003',
		title: 'This widget needs a higher role'
	},
	MODULE_NOT_INSTALLED: {
		code: 'WEB-MOD-001',
		title: 'Module is not installed'
	},
	NAV_EXTERNAL: {
		code: 'WEB-NAV-001',
		title: 'Only paths inside the app can be opened this way'
	}
});
