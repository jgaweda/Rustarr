/** User-facing text of the shell. Plain short sentences, sentence case. */
import { PRODUCT_NAME, PRODUCT_TITLE } from '@platform/web-sdk/brand';

export const strings = {
	product: PRODUCT_TITLE,
	skipToContent: 'Skip to content',
	overlays: {
		notifications: 'Notifications',
		dismiss: 'Dismiss',
		cancel: 'Cancel',
		confirm: 'Confirm'
	},
	nav: {
		spaces: 'Spaces',
		sections: 'Sections',
		views: 'Views',
		more: 'More',
		settings: 'Settings',
		signOut: 'Sign out',
		signedInAs: (name: string) => `Signed in as ${name}`,
		healthDegraded: 'This module is degraded.',
		healthDown: 'This module is down.'
	},
	boot: {
		loading: `Starting ${PRODUCT_NAME}`,
		failedTitle: 'The server could not be reached',
		retry: 'Try again'
	},
	unsigned: {
		banner: 'Unsigned modules are allowed. Only enable modules you trust.',
		detail:
			'This server runs with PF_ALLOW_UNSIGNED set. Packs are installed without a signature check.'
	},
	env: {
		staging: 'Staging. This instance cannot change anything outside itself.',
		dev: 'Development build.'
	},
	auth: {
		signInTitle: 'Sign in',
		signInBody: `Sign in to ${PRODUCT_NAME}.`,
		username: 'Username',
		password: 'Password',
		confirmPassword: 'Repeat password',
		signIn: 'Sign in',
		signingIn: 'Signing in',
		setupTitle: 'Create the admin account',
		setupBody: `This is the first start of ${PRODUCT_NAME}. The account you create here is the admin.`,
		createAccount: 'Create account',
		creating: 'Creating account',
		mismatch: 'The passwords do not match.',
		required: 'Enter a username and a password.',
		setupDone: 'The admin account is ready.'
	},
	home: {
		title: 'Home',
		emptyTitle: 'Nothing on the home screen yet',
		emptyBody: 'A module shows the home screen. Enable one in Settings, Modules.',
		emptyBodyViewer: 'A module shows the home screen. Ask an admin to enable one.',
		openModules: 'Open Modules'
	},
	host: {
		loading: 'Loading the page',
		notInstalledTitle: 'Module is not installed',
		notInstalledBody: (name: string) => `${name} is not installed. An admin can enable it in Settings, Modules.`,
		notInstalledGeneric: 'The module for this page is not installed. An admin can enable it in Settings, Modules.',
		unavailableTitle: 'Module unavailable',
		unavailableBody: (name: string, state: string) => `${name} is ${state}. Its pages come back when it is running again.`,
		noModuleTitle: 'This page has no module',
		noModuleBody: 'The navigation lists this page, but the module that renders it could not be found.',
		notFoundTitle: 'Page not found',
		notFoundBody: 'Nothing lives at this address.',
		goHome: 'Go home',
		openModules: 'Open Modules'
	},
	settings: {
		title: 'Settings',
		general: 'Module settings',
		modules: 'Modules',
		noSettings: 'No installed module has settings.',
		saved: 'Saved',
		saving: 'Saving',
		adminOnly: 'Only an admin can change this.',
		ms: 'ms'
	},
	modules: {
		title: 'Modules',
		installed: 'Installed',
		available: 'Available',
		noneInstalled: 'No modules are installed yet.',
		noneAvailable: 'Every module in the catalog is installed.',
		catalogFailed: 'The catalog could not be loaded',
		enable: 'Enable',
		enableTitle: (name: string) => `Enable ${name}?`,
		enableBody: 'The module is downloaded, checked and started. It asks for these permissions:',
		enableBodyNone: 'The module is downloaded, checked and started. It asks for no extra permissions.',
		enabling: 'Enabling',
		enabled: (name: string) => `${name} is running.`,
		enableFailed: (name: string) => `${name} could not be enabled.`,
		disable: 'Disable',
		disableTitle: (name: string) => `Disable ${name}?`,
		disableBody: 'The module is stopped and its code is removed. Its data is kept unless you delete it.',
		deleteData: 'Also delete data',
		deleteDataHelp: 'Removes everything this module stored. This cannot be undone.',
		disabled: (name: string) => `${name} is disabled.`,
		restart: 'Restart',
		restarted: (name: string) => `${name} is restarting.`,
		logs: 'Logs',
		hideLogs: 'Hide logs',
		noLogs: 'No log lines.',
		refresh: 'Refresh',
		cancel: 'Cancel',
		version: 'Version',
		size: 'Download size',
		permissions: 'Permissions',
		noPermissions: 'No extra permissions',
		internal: 'Test pack',
		viewerNote: 'Only an admin can enable or disable modules.'
	},
	permissions: {
		network: 'Make network requests',
		docker_socket: 'Control Docker through its socket',
		host_proc: 'Read host process and system data',
		host_fs_read: 'Read files on the host',
		media_write: 'Change media files',
		spawn_process: 'Start other programs',
		public_http: 'Serve pages without sign in',
		share_store: 'Store shared files'
	} as Record<string, string>,
	states: {
		available: 'available',
		installing: 'installing',
		starting: 'starting',
		running: 'running',
		degraded: 'degraded',
		stopping: 'stopping',
		crashed: 'crashed',
		failed: 'failed'
	} as Record<string, string>,
	health: {
		ok: 'Healthy',
		degraded: 'Degraded',
		down: 'Down'
	} as Record<string, string>
};
