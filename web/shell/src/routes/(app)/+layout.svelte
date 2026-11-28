<!--
	The shell chrome around every signed-in page. Selection follows the navigation target
	(shellUrl reads `navigating.to`), so the rail and tabs move on the next frame after a click.
-->
<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import { page } from '$app/state';
	import { tick, type Snippet } from 'svelte';
	import { errorInfo } from '@platform/web-sdk';
	import { api } from '$lib/api/client';
	import { focusPageHeading, requestPageFocus } from '$lib/shell/a11y';
	import AppShell from '$lib/shell/AppShell.svelte';
	import { syncBadgeTopics } from '$lib/shell/badges.svelte';
	import { loadManifest, shell, watchManifest } from '$lib/shell/manifest.svelte';
	import { locate, normalizePath, type NavLocation } from '$lib/shell/nav';
	import { shellUrl } from '$lib/shell/nav-url.svelte';
	import { toast } from '$lib/shell/overlays.svelte';
	import { rememberSection } from '$lib/shell/space-memory';
	import { strings } from '$lib/shell/strings';

	let { children }: { children: Snippet } = $props();

	const NOWHERE: NavLocation = { space: null, section: null, view: null };

	const target = $derived(normalizePath(shellUrl().pathname));
	const settingsActive = $derived(target === '/settings' || target.startsWith('/settings/'));
	const location = $derived(settingsActive ? NOWHERE : locate(shell.nav, target));
	const title = $derived(
		settingsActive
			? strings.settings.title
			: (location.space?.label ?? (target === '/' ? strings.home.title : strings.product))
	);
	const signedIn = $derived(!!shell.user);

	$effect(() => {
		if (!signedIn) return;
		return watchManifest();
	});

	$effect(() => {
		const topics = shell.nav.spaces.flatMap((s) =>
			s.sections.map((x) => x.badgeTopic).filter((t): t is string => !!t)
		);
		syncBadgeTopics(signedIn ? topics : []);
		return () => syncBadgeTopics([]);
	});

	// The accent follows the navigation target (FE 5.1).
	$effect(() => {
		const root = document.documentElement;
		const sp = location.space;
		if (sp) {
			root.dataset.space = sp.id;
			root.dataset.accent = sp.accent;
		} else {
			delete root.dataset.space;
			delete root.dataset.accent;
		}
	});

	afterNavigate((nav) => {
		const here = locate(shell.nav, page.url.pathname);
		if (here.space && here.section) rememberSection(here.space.id, normalizePath(page.url.pathname));
		if (nav.type === 'enter') return;
		requestPageFocus();
		// Shell pages have their heading now; module pages focus it after they mount.
		void tick().then(() => focusPageHeading(false));
	});

	async function signOut() {
		try {
			await api('/auth/logout', { method: 'POST', noRedirect: true });
		} catch (e) {
			toast({ message: errorInfo(e).message, tone: 'error' });
		}
		await loadManifest().catch(() => {});
	}
</script>

{#if shell.manifest?.user}
	<AppShell
		model={shell.nav}
		{location}
		{settingsActive}
		{title}
		user={shell.manifest.user}
		flags={shell.manifest.flags}
		onsignout={signOut}
	>
		{@render children()}
	</AppShell>
{/if}
