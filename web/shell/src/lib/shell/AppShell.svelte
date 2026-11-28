<!--
	The shell chrome (FE 4.1): space rail (tablet and desktop), top bar, section tabs, view
	tabs, the page in <main>, and the bottom bar on phones. A skip link targets <main>.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ShellFlags, UserInfo } from '$lib/api/generated';
	import MobileTabBar from './MobileTabBar.svelte';
	import type { NavLocation, NavModel } from './nav';
	import SectionTabs from './SectionTabs.svelte';
	import SpaceRail from './SpaceRail.svelte';
	import { strings } from './strings';
	import TopBar from './TopBar.svelte';
	import ViewTabs from './ViewTabs.svelte';

	interface Props {
		model: NavModel;
		location: NavLocation;
		/** Settings and other shell pages: no space is active. */
		settingsActive: boolean;
		title: string;
		user: UserInfo | null;
		flags: ShellFlags | null;
		onsignout: () => void;
		children: Snippet;
	}

	let { model, location, settingsActive, title, user, flags, onsignout, children }: Props = $props();

	const views = $derived(location.section?.views ?? []);
</script>

<a
	href="#main-content"
	class="sr-only z-(--z-tooltip) rounded-(--radius-m) bg-accent px-4 py-2 text-on-accent focus:not-sr-only focus:fixed focus:top-2 focus:left-2"
>
	{strings.skipToContent}
</a>

<div class="flex h-dvh overflow-hidden bg-surface-0 text-fg-1">
	<SpaceRail spaces={model.spaces} activeSpace={location.space?.id ?? null} {settingsActive} />

	<div class="flex min-w-0 flex-1 flex-col">
		<TopBar {title} {user} {onsignout} />

		{#if flags?.allow_unsigned}
			<p role="status" class="border-b border-warn/40 bg-warn/10 px-(--gutter) py-2 text-footnote text-warn">
				{strings.unsigned.banner}
			</p>
		{/if}
		{#if flags?.env === 'staging'}
			<p role="status" class="border-b border-info/40 bg-info/10 px-(--gutter) py-2 text-footnote text-info">
				{strings.env.staging}
			</p>
		{/if}

		{#if !settingsActive && location.space}
			<SectionTabs sections={location.space.sections} active={location.section?.key ?? null} />
		{/if}

		<main
			id="main-content"
			tabindex="-1"
			class="vt-page min-h-0 flex-1 overflow-y-auto px-(--gutter) pt-4 pb-[calc(var(--tabbar-h)+var(--safe-area-bottom)+1rem)] outline-none sm:pb-6"
		>
			{#if views.length > 1 && !settingsActive}
				<div class="mb-4 flex justify-end">
					<ViewTabs {views} active={location.view?.id ?? null} />
				</div>
			{/if}
			{@render children()}
		</main>
	</div>

	<MobileTabBar spaces={model.spaces} activeSpace={location.space?.id ?? null} {settingsActive} />
</div>
