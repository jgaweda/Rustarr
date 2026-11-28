<!--
	Boot: install the host object, load the manifest, apply preferences, and guard the routes.
	- Before the first admin exists every URL goes to /setup.
	- Signed out, every URL goes to /login?next=<url>.
	- Signed in, /login and /setup go to `next` or home.
-->
<script lang="ts">
	import '../app.css';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount, type Snippet } from 'svelte';
	import { PRODUCT_TITLE } from '@platform/web-sdk/brand';
	import { ErrorState } from '@platform/ui';
	import { configureClient } from '$lib/api/client';
	import ConfirmHost from '$lib/shell/ConfirmHost.svelte';
	import { installHost } from '$lib/shell/host-object';
	import { loadManifest, shell } from '$lib/shell/manifest.svelte';
	import { applyPrefs, readPrefs } from '$lib/shell/prefs';
	import { strings } from '$lib/shell/strings';
	import Toaster from '$lib/shell/Toaster.svelte';

	let { children }: { children: Snippet } = $props();

	// Before anything else renders, so no module can load without the host object.
	installHost();
	// A 401 anywhere: refetch the manifest; the guard below moves to /login.
	configureClient({ onUnauthorized: () => void loadManifest().catch(() => {}) });

	onMount(() => {
		void loadManifest().catch(() => {});
	});

	function safeNext(next: string | null): string {
		if (!next || !next.startsWith('/') || next.startsWith('//')) return '/';
		if (next === '/login' || next.startsWith('/login?') || next === '/setup') return '/';
		return next;
	}

	type Gate = 'wait' | 'render' | { to: string };

	const gate: Gate = $derived.by(() => {
		const m = shell.manifest;
		if (!m) return 'wait';
		const path = page.url.pathname;
		const authPage = path === '/login' || path === '/setup';
		if (m.flags.needs_setup) return path === '/setup' ? 'render' : { to: '/setup' };
		if (!m.user) {
			if (path === '/login') return 'render';
			return { to: `/login?next=${encodeURIComponent(path + page.url.search)}` };
		}
		if (authPage) return { to: safeNext(page.url.searchParams.get('next')) };
		return 'render';
	});

	$effect(() => {
		const g = gate;
		if (typeof g === 'object') void goto(g.to, { replaceState: true });
	});

	$effect(() => {
		applyPrefs(readPrefs(shell.manifest?.user?.prefs));
	});
</script>

<svelte:head>
	<title>{PRODUCT_TITLE}</title>
</svelte:head>

{#if gate === 'render'}
	{@render children()}
{:else if !shell.manifest && shell.error}
	<main id="main-content" class="flex min-h-dvh items-center justify-center bg-surface-0 p-6">
		<ErrorState
			level={1}
			title={strings.boot.failedTitle}
			error={shell.error}
			onretry={() => void loadManifest().catch(() => {})}
		/>
	</main>
{:else}
	<div class="min-h-dvh bg-surface-0" aria-busy="true">
		<span class="sr-only" role="status">{strings.boot.loading}</span>
	</div>
{/if}

<Toaster />
<ConfirmHost />
