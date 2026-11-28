<script lang="ts">
	import { page } from '$app/state';
	import type { Snippet } from 'svelte';
	import { roving } from '$lib/shell/a11y';
	import { strings } from '$lib/shell/strings';

	let { children }: { children: Snippet } = $props();

	const tabs = [
		{ href: '/settings', label: strings.settings.general },
		{ href: '/settings/modules', label: strings.settings.modules }
	];
</script>

<div class="mx-auto flex max-w-4xl flex-col gap-6">
	<h1 class="text-title-1 text-fg-1">{strings.settings.title}</h1>
	<nav aria-label={strings.settings.title} class="border-b border-line-1">
		<ul class="flex gap-1" use:roving={{ orientation: 'horizontal' }}>
			{#each tabs as t (t.href)}
				{@const active = page.url.pathname === t.href}
				<li>
					<a
						href={t.href}
						data-roving
						aria-current={active ? 'page' : undefined}
						class="relative flex h-11 items-center px-3 text-callout {active ? 'text-fg-1' : 'text-fg-2 hover:text-fg-1'}"
					>
						{t.label}
						{#if active}
							<span class="absolute inset-x-3 -bottom-px h-0.5 rounded-full bg-accent" aria-hidden="true"></span>
						{/if}
					</a>
				</li>
			{/each}
		</ul>
	</nav>
	{@render children()}
</div>
