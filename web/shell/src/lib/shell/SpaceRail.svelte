<!--
	Level 1 navigation on tablet and desktop (FE 4.1): a left rail, 56px on tablet with icons,
	64px on desktop with a small label. At most 7 spaces; the rest go into a "More" popover.
	Settings is pinned at the bottom and is not a space.
-->
<script lang="ts">
	import { badges } from './badges.svelte';
	import Icon from './Icon.svelte';
	import { healthTone, splitOverflow, worstTone, type NavSpace, type Tone } from './nav';
	import { roving } from './a11y';
	import { spaceHref } from './space-memory';
	import { strings } from './strings';

	interface Props {
		spaces: NavSpace[];
		activeSpace: string | null;
		settingsActive: boolean;
	}

	let { spaces, activeSpace, settingsActive }: Props = $props();

	const split = $derived(splitOverflow(spaces, 7));
	const overflowActive = $derived(split.overflow.some((s) => s.id === activeSpace));

	function spaceTone(space: NavSpace): Tone | null {
		return worstTone(
			space.sections.flatMap((s) => [
				s.badgeTopic ? (badges.byTopic[s.badgeTopic]?.tone ?? null) : null,
				healthTone(s.health)
			])
		);
	}

	const toneClass: Record<Tone, string> = {
		neutral: 'bg-fg-3',
		info: 'bg-info',
		warn: 'bg-warn',
		error: 'bg-error'
	};
</script>

{#snippet item(space: NavSpace)}
	{@const active = space.id === activeSpace}
	{@const tone = spaceTone(space)}
	<a
		href={spaceHref(space)}
		data-roving
		aria-current={active ? 'page' : undefined}
		class="group relative flex flex-col items-center justify-center gap-1 rounded-(--radius-m) py-2 transition-colors duration-(--duration-fast) sm:h-12 lg:h-14 {active
			? 'text-fg-1'
			: 'text-fg-2 hover:text-fg-1'}"
	>
		{#if active}
			<span
				class="absolute inset-0 rounded-(--radius-m) bg-accent-soft"
				style="view-transition-name: rail-ink"
				aria-hidden="true"
			></span>
		{/if}
		<span class="relative {active ? 'text-accent' : ''}">
			<Icon name={space.icon} size={22} />
			{#if tone && tone !== 'neutral'}
				<span class="absolute -top-0.5 -right-1 size-2 rounded-full ring-2 ring-surface-1 {toneClass[tone]}" aria-hidden="true"></span>
			{/if}
		</span>
		<span class="relative hidden text-caption lg:block">{space.label}</span>
		<span class="sr-only lg:hidden">{space.label}</span>
	</a>
{/snippet}

<nav
	aria-label={strings.nav.spaces}
	class="vt-rail hidden h-full flex-col border-r border-line-1 bg-surface-1 px-1.5 py-2 sm:flex sm:w-14 lg:w-16"
>
	<div class="flex flex-col gap-1" use:roving={{ orientation: 'vertical' }}>
		{#each split.visible as space (space.id)}
			{@render item(space)}
		{/each}
		{#if split.overflow.length > 0}
			<button
				type="button"
				data-roving
				popovertarget="rail-more"
				aria-current={overflowActive ? 'page' : undefined}
				class="flex flex-col items-center justify-center gap-1 rounded-(--radius-m) py-2 text-fg-2 hover:text-fg-1 sm:h-12 lg:h-14"
			>
				<Icon name="ellipsis" size={22} />
				<span class="hidden text-caption lg:block">{strings.nav.more}</span>
				<span class="sr-only lg:hidden">{strings.nav.more}</span>
			</button>
		{/if}
	</div>

	<div class="mt-auto flex flex-col gap-1">
		<a
			href="/settings"
			aria-current={settingsActive ? 'page' : undefined}
			class="relative flex flex-col items-center justify-center gap-1 rounded-(--radius-m) py-2 sm:h-12 lg:h-14 {settingsActive
				? 'bg-accent-soft text-fg-1'
				: 'text-fg-2 hover:text-fg-1'}"
		>
			<span class={settingsActive ? 'text-accent' : ''}><Icon name="settings" size={22} /></span>
			<span class="hidden text-caption lg:block">{strings.nav.settings}</span>
			<span class="sr-only lg:hidden">{strings.nav.settings}</span>
		</a>
	</div>
</nav>

{#if split.overflow.length > 0}
	<div
		id="rail-more"
		popover="auto"
		class="min-w-56 rounded-(--radius-l) border border-line-1 bg-surface-2 p-1.5 text-fg-1 shadow-(--shadow-float)"
	>
		<ul class="flex flex-col gap-0.5">
			{#each split.overflow as space (space.id)}
				<li>
					<a
						href={spaceHref(space)}
						aria-current={space.id === activeSpace ? 'page' : undefined}
						class="flex h-10 items-center gap-3 rounded-(--radius-m) px-3 text-body hover:bg-surface-3 aria-[current=page]:text-accent"
						onclick={(e) => (e.currentTarget.closest('[popover]') as HTMLElement | null)?.hidePopover()}
					>
						<Icon name={space.icon} size={18} />
						{space.label}
					</a>
				</li>
			{/each}
		</ul>
	</div>
{/if}
