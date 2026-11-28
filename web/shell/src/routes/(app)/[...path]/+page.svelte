<!--
	Every URL the shell does not own is rendered by a module (FE 2.3). Home `/` too: the
	dashboard module claims it with the route pattern `/`.
-->
<script lang="ts">
	import { page } from '$app/state';
	import { EmptyState, Button } from '@platform/ui';
	import { lookupKnownRoute } from '$lib/shell/known-routes';
	import { shell } from '$lib/shell/manifest.svelte';
	import ModuleHost from '$lib/shell/ModuleHost.svelte';
	import { matchRoute, normalizePath } from '$lib/shell/nav';
	import { strings } from '$lib/shell/strings';

	const pathname = $derived(normalizePath(page.url.pathname));
	const query = $derived(new URLSearchParams(page.url.search));
	const modules = $derived(shell.manifest?.modules ?? []);
	const match = $derived(matchRoute(shell.nav, pathname));
	const mod = $derived(match?.module ? (modules.find((m) => m.id === match.module) ?? null) : null);
	const known = $derived(!match && pathname !== '/' ? lookupKnownRoute(pathname) : null);
	const knownMod = $derived(known ? (modules.find((m) => m.id === known.module) ?? null) : null);
	const isAdmin = $derived(shell.user?.role === 'admin');
</script>

{#snippet modulesLink()}
	{#if isAdmin}
		<Button href="/settings/modules" variant="primary">{strings.host.openModules}</Button>
	{/if}
{/snippet}

{#if match && mod && mod.web_base}
	{#key `${mod.id}@${mod.version}#${match.page}`}
		<ModuleHost module={mod} page={match.page} params={match.params} {query} view={match.view?.id ?? null} />
	{/key}
{:else if match}
	<EmptyState level={1} title={strings.host.noModuleTitle} body={strings.host.noModuleBody} />
{:else if pathname === '/'}
	<EmptyState
		level={1}
		title={strings.home.emptyTitle}
		body={isAdmin ? strings.home.emptyBody : strings.home.emptyBodyViewer}
		action={modulesLink}
	/>
{:else if known && knownMod && knownMod.state !== 'running' && knownMod.state !== 'degraded'}
	<EmptyState
		level={1}
		title={strings.host.unavailableTitle}
		body={knownMod.last_error ?? strings.host.unavailableBody(knownMod.name, strings.states[knownMod.state] ?? knownMod.state)}
	/>
{:else if known && !knownMod}
	<EmptyState
		level={1}
		title={strings.host.notInstalledTitle}
		body={strings.host.notInstalledBody(known.name)}
		action={modulesLink}
	/>
{:else}
	<EmptyState level={1} title={strings.host.notFoundTitle} body={strings.host.notFoundBody}>
		{#snippet action()}
			<Button href="/">{strings.host.goHome}</Button>
		{/snippet}
	</EmptyState>
{/if}
