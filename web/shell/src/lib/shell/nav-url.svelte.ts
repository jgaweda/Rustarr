import { navigating, page } from '$app/state';

/**
 * The URL the shell should treat as current: the navigation target while a
 * navigation is in flight, so the active sidebar row, tab and title switch
 * the moment a link is clicked instead of when its data has loaded.
 */
export function shellUrl(): typeof page.url {
	return navigating.to?.url ?? page.url;
}
