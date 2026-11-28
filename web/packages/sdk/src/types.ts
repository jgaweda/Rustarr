/**
 * The module entry contract, `web_api` 1.x (docs/platform/02-FRONTEND.md section 2.1).
 *
 * A module's `src/entry.ts` default-exports a `ModuleEntry`. The shell imports
 * `/m/<id>/<version>/entry.js`, checks `webApi`, and calls a page or widget loader.
 */
import type { Role, WidgetSize } from './wire';

/** The major version of the browser contract this SDK implements. */
export const WEB_API_MAJOR = 1 as const;

export interface ModuleEntry {
	webApi: typeof WEB_API_MAJOR;
	/** Key = `RouteSpec.page` from the manifest. */
	pages: Record<string, PageLoader>;
	/** Key = the widget id after the dot, for example `cpu` for `system.cpu`. */
	widgets: Record<string, WidgetLoader>;
	/** Command palette entries. */
	actions?: PaletteAction[];
}

export type PageLoader = () => Promise<Mountable<PageProps>>;
export type WidgetLoader = () => Promise<Mountable<WidgetProps>>;

export interface MountHandle<P> {
	update(props: P): void;
	destroy(): void;
}

export interface Mountable<P> {
	mount(target: HTMLElement, props: P): MountHandle<P>;
}

export interface PageProps {
	/** Values of `:param` segments in the matched `RouteSpec.pattern`. */
	params: Record<string, string>;
	query: URLSearchParams;
	/** The active view id from the nav entry's `views`, or null. */
	view: string | null;
}

export interface WidgetProps {
	size: WidgetSize;
	config: unknown;
}

export interface PaletteAction {
	id: string;
	label: string;
	/** Extra words the palette matches on. */
	keywords?: string[];
	/** Hidden from users below this role. Default `viewer`. */
	minRole?: Role;
	/** Either a path to go to or a function to run. */
	path?: string;
	run?: () => void | Promise<void>;
}
