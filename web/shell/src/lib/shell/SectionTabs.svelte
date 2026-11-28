<!--
	Level 2 navigation (FE 4.1, 4.2): a row of links under the top bar with one ink element.
	Links, not ARIA tabs: <nav aria-label="Sections"> with aria-current="page". The row scrolls
	sideways when it does not fit. Badges and health dots sit next to the label.
-->
<script lang="ts">
	import { Badge } from '@platform/ui';
	import { badges } from './badges.svelte';
	import { roving } from './a11y';
	import { healthTone, type NavSection } from './nav';
	import { preloadOnIntent } from './preload';
	import { strings } from './strings';

	interface Props {
		sections: NavSection[];
		active: string | null;
	}

	let { sections, active }: Props = $props();

	const dot: Record<string, string> = { info: 'bg-info', warn: 'bg-warn', error: 'bg-error', neutral: 'bg-fg-3' };
</script>

{#if sections.length > 0}
	<nav aria-label={strings.nav.sections} class="vt-tabs border-b border-line-1">
		<ul
			class="rail-scroller flex gap-1 overflow-x-auto px-(--gutter)"
			use:roving={{ orientation: 'horizontal' }}
		>
			{#each sections as s (s.key)}
				{@const isActive = s.key === active}
				{@const badge = s.badgeTopic ? badges.byTopic[s.badgeTopic] : undefined}
				{@const health = healthTone(s.health)}
				<li class="shrink-0">
					<a
						href={s.path}
						data-roving
						use:preloadOnIntent
						aria-current={isActive ? 'page' : undefined}
						title={health === 'error' ? strings.nav.healthDown : health === 'warn' ? strings.nav.healthDegraded : undefined}
						class="relative flex h-11 items-center gap-2 px-3 text-callout transition-colors duration-(--duration-fast) {isActive
							? 'text-fg-1'
							: 'text-fg-2 hover:text-fg-1'}"
					>
						{s.label}
						{#if badge?.count != null && badge.count > 0}
							<Badge tone={badge.tone}>
								{badge.count}
							</Badge>
						{:else if badge && badge.tone !== 'neutral'}
							<span class="size-1.5 rounded-full {dot[badge.tone]}" aria-hidden="true"></span>
						{/if}
						{#if health}
							<span class="size-1.5 rounded-full {dot[health]}" aria-hidden="true"></span>
							<span class="sr-only">{health === 'error' ? strings.nav.healthDown : strings.nav.healthDegraded}</span>
						{/if}
						{#if isActive}
							<span
								class="absolute inset-x-3 -bottom-px h-0.5 rounded-full bg-accent"
								style="view-transition-name: tab-ink"
								aria-hidden="true"
							></span>
						{/if}
					</a>
				</li>
			{/each}
		</ul>
	</nav>
{/if}
