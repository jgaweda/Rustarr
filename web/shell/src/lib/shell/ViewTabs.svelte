<!--
	Level 3 navigation (FE 4.1): a segmented control of links. A view is a real URL, so it is
	linkable and the back button works. Right aligned on desktop, full width on phones.
-->
<script lang="ts">
	import type { NavView } from '$lib/api/generated';
	import { roving } from './a11y';
	import { preloadOnIntent } from './preload';
	import { strings } from './strings';

	interface Props {
		views: NavView[];
		active: string | null;
	}

	let { views, active }: Props = $props();
</script>

{#if views.length > 1}
	<nav aria-label={strings.nav.views} class="w-full sm:w-auto">
		<ul
			class="flex w-full rounded-(--radius-m) border border-line-1 bg-surface-1 p-0.5 sm:w-auto"
			use:roving={{ orientation: 'horizontal' }}
		>
			{#each views as v (v.id)}
				{@const isActive = v.id === active}
				<li class="flex-1 sm:flex-none">
					<a
						href={v.path}
						data-roving
						use:preloadOnIntent
						aria-current={isActive ? 'page' : undefined}
						class="relative flex h-8 items-center justify-center rounded-(--radius-s) px-3 text-footnote transition-colors duration-(--duration-fast) {isActive
							? 'text-fg-1'
							: 'text-fg-2 hover:text-fg-1'}"
					>
						{#if isActive}
							<span
								class="absolute inset-0 rounded-(--radius-s) bg-surface-3"
								style="view-transition-name: view-ink"
								aria-hidden="true"
							></span>
						{/if}
						<span class="relative">{v.label}</span>
					</a>
				</li>
			{/each}
		</ul>
	</nav>
{/if}
