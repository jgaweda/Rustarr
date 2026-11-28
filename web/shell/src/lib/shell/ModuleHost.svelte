<!--
	Renders one module page (FE 2.3). The caller has matched the URL to a module and a page key.

	- Not running: the "Module unavailable" state with its health message.
	- Otherwise: load the entry (module-loader), call entry.pages[page](), mount into a target
	  element the shell owns. URL changes on the same page call update(props). Leaving calls
	  destroy().
	- Any error from load or mount shows the shell's error state with a retry. A module bundle
	  can never blank the shell.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { pfError, type MountHandle, type PageProps } from '@platform/web-sdk';
	import { EmptyState, ErrorState, Skeleton } from '@platform/ui';
	import type { ModuleInfo } from '$lib/api/generated';
	import { focusPageHeading } from './a11y';
	import { loadPage } from './module-loader';
	import { CODES } from './codes';
	import { strings } from './strings';

	interface Props {
		module: ModuleInfo;
		page: string;
		params: Record<string, string>;
		query: URLSearchParams;
		view: string | null;
	}

	let { module, page, params, query, view }: Props = $props();

	let target: HTMLDivElement | null = $state(null);
	let status: 'loading' | 'ready' | 'error' = $state('loading');
	let error: unknown = $state(null);
	let attempt = $state(0);
	/** Not reactive on purpose: the props effect must not re-run when it is set. */
	let handle: MountHandle<PageProps> | null = null;
	/** Show the skeleton only for loads slower than 100 ms (FE 6.2). */
	let showSkeleton = $state(false);

	const running = $derived(module.state === 'running' || module.state === 'degraded');
	// A string, so a refetched manifest with the same module and version does not remount.
	const mountKey = $derived(`${module.id}@${module.version}#${page}`);

	function currentProps(): PageProps {
		return { params, query, view };
	}

	// Mount: re-runs when the module, its version, the page key or the retry counter changes.
	$effect(() => {
		void mountKey;
		void attempt;
		const el = target;
		if (!el || !running) return;
		const mod = untrack(() => module);
		const key = untrack(() => page);

		let cancelled = false;
		let mine: MountHandle<PageProps> | null = null;
		status = 'loading';
		error = null;
		showSkeleton = false;
		const skeletonTimer = setTimeout(() => {
			if (!cancelled && status === 'loading') showSkeleton = true;
		}, 100);

		loadPage(mod, key)
			.then((mountable) => {
				if (cancelled) return;
				try {
					mine = mountable.mount(el, untrack(currentProps));
				} catch (e) {
					throw pfError(CODES.LOAD_MOUNT, `${mod.name}: ${String((e as Error)?.message ?? e)}`, { module: mod.id, page: key }, e);
				}
				handle = mine;
				status = 'ready';
				queueMicrotask(() => focusPageHeading(true));
			})
			.catch((e: unknown) => {
				if (cancelled) return;
				console.error(e);
				error = e;
				status = 'error';
				el.replaceChildren();
			})
			.finally(() => clearTimeout(skeletonTimer));

		return () => {
			cancelled = true;
			clearTimeout(skeletonTimer);
			if (mine) {
				try {
					mine.destroy();
				} catch (e) {
					console.error(e);
				}
			}
			if (handle === mine) handle = null;
			el.replaceChildren();
		};
	});

	// Update: same page, new URL.
	$effect(() => {
		const next = currentProps();
		if (!handle) return;
		try {
			handle.update(next);
		} catch (e) {
			console.error(e);
		}
	});

	function retry() {
		attempt++;
	}
</script>

{#if !running}
	<EmptyState
		level={1}
		title={strings.host.unavailableTitle}
		body={module.last_error ?? strings.host.unavailableBody(module.name, strings.states[module.state] ?? module.state)}
	/>
{:else}
	{#if status === 'loading' && showSkeleton}
		<div class="flex flex-col gap-4 p-1" aria-label={strings.host.loading}>
			<Skeleton class="h-8 w-48" />
			<Skeleton lines={3} announce={false} class="max-w-xl" />
			<Skeleton class="h-40 w-full" announce={false} />
		</div>
	{/if}
	{#if status === 'error'}
		<ErrorState
			level={1}
			{error}
			onretry={retry}
			context={{ module: module.id, version: module.version, page }}
		/>
	{/if}
	<div
		bind:this={target}
		class="module-page min-h-0"
		class:hidden={status === 'error'}
		data-module={module.id}
		data-page={page}
	></div>
{/if}
