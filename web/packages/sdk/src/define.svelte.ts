/**
 * `definePage` and `defineWidget`: wrap a Svelte 5 component into a `Mountable`, so the
 * shell can mount it without sharing a Svelte runtime with the module.
 *
 * Props are held in a `$state` object. `update` assigns the new values into it, so the
 * component reacts without being remounted.
 */
import { mount, unmount, type Component } from 'svelte';
import type { Mountable, MountHandle, PageProps, WidgetProps } from './types';

function defineMountable<P extends object>(component: Component<P>): Mountable<P> {
	return {
		mount(target: HTMLElement, initial: P): MountHandle<P> {
			const props = $state({ ...initial }) as P;
			const instance = mount(component, { target, props });
			let alive = true;
			return {
				update(next: P) {
					if (!alive) return;
					Object.assign(props, next);
				},
				destroy() {
					if (!alive) return;
					alive = false;
					void unmount(instance);
				}
			};
		}
	};
}

// The components are typed loosely on purpose: a page component may declare only the props
// it reads, and Svelte's Component type is contravariant in its props.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function definePage(component: Component<any>): Mountable<PageProps> {
	return defineMountable<PageProps>(component as Component<PageProps>);
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function defineWidget(component: Component<any>): Mountable<WidgetProps> {
	return defineMountable<WidgetProps>(component as Component<WidgetProps>);
}
