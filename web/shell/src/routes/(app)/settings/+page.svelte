<!--
	Module settings: one generated form per installed module that declares settings.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { Card, EmptyState, ErrorState, Skeleton } from '@platform/ui';
	import { api } from '$lib/api/client';
	import type { ModuleSettingsResponse } from '$lib/api/types';
	import { shell } from '$lib/shell/manifest.svelte';
	import SettingField from '$lib/shell/SettingField.svelte';
	import { strings } from '$lib/shell/strings';

	const groups = $derived(shell.manifest?.settings.filter((g) => g.specs.length > 0) ?? []);
	const isAdmin = $derived(shell.user?.role === 'admin');

	function moduleName(id: string): string {
		return shell.manifest?.modules.find((m) => m.id === id)?.name ?? id;
	}

	type Load = { status: 'loading' } | { status: 'ready'; data: ModuleSettingsResponse } | { status: 'error'; error: unknown };
	let loads: Record<string, Load> = $state({});

	function load(module: string) {
		loads[module] = { status: 'loading' };
		api<ModuleSettingsResponse>(`/settings/${encodeURIComponent(module)}`)
			.then((data) => (loads[module] = { status: 'ready', data }))
			.catch((error: unknown) => (loads[module] = { status: 'error', error }));
	}

	$effect(() => {
		for (const g of groups) {
			if (!untrack(() => g.module in loads)) load(g.module);
		}
	});
</script>

<svelte:head><title>{strings.settings.title}</title></svelte:head>

{#if groups.length === 0}
	<EmptyState title={strings.settings.noSettings} />
{:else}
	<div class="flex flex-col gap-4">
		{#each groups as g (g.module)}
			{@const entry = loads[g.module]}
			<Card title={moduleName(g.module)}>
				{#if !entry || entry.status === 'loading'}
					<Skeleton lines={4} class="max-w-md" />
				{:else if entry.status === 'error'}
					<ErrorState compact error={entry.error} onretry={() => load(g.module)} />
				{:else}
					<div class="divide-y divide-line-1">
						{#each entry.data.specs.length > 0 ? entry.data.specs : g.specs as spec (spec.key)}
							<SettingField
								module={g.module}
								{spec}
								value={entry.data.values[spec.key]}
								canEdit={isAdmin || !spec.admin_only}
							/>
						{/each}
					</div>
				{/if}
			</Card>
		{/each}
	</div>
{/if}
