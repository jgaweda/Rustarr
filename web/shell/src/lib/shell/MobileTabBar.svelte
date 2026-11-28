<!--
	Level 1 navigation on phones (FE 4.1): a bottom bar with up to 4 spaces plus "More". More
	opens a sheet with the other spaces and Settings.
-->
<script lang="ts">
	import Icon from './Icon.svelte';
	import { splitOverflow, type NavSpace } from './nav';
	import { spaceHref } from './space-memory';
	import { strings } from './strings';

	interface Props {
		spaces: NavSpace[];
		activeSpace: string | null;
		settingsActive: boolean;
	}

	let { spaces, activeSpace, settingsActive }: Props = $props();

	const split = $derived(splitOverflow(spaces, 4));
	const moreActive = $derived(settingsActive || split.overflow.some((s) => s.id === activeSpace));

	function close(e: Event) {
		(e.currentTarget as HTMLElement).closest<HTMLElement>('[popover]')?.hidePopover();
	}
</script>

<nav
	aria-label={strings.nav.spaces}
	class="vt-tabbar material-chrome fixed inset-x-0 bottom-0 z-(--z-chrome) border-t border-line-1 pb-(--safe-area-bottom) sm:hidden"
>
	<ul class="flex h-(--tabbar-h)">
		{#each split.visible as space (space.id)}
			{@const active = space.id === activeSpace}
			<li class="flex-1">
				<a
					href={spaceHref(space)}
					aria-current={active ? 'page' : undefined}
					class="flex h-full flex-col items-center justify-center gap-0.5 text-caption {active ? 'text-accent' : 'text-fg-2'}"
				>
					<Icon name={space.icon} size={22} />
					{space.label}
				</a>
			</li>
		{/each}
		<li class="flex-1">
			<button
				type="button"
				popovertarget="tabbar-more"
				aria-current={moreActive ? 'page' : undefined}
				class="flex h-full w-full flex-col items-center justify-center gap-0.5 text-caption {moreActive ? 'text-accent' : 'text-fg-2'}"
			>
				<Icon name="ellipsis" size={22} />
				{strings.nav.more}
			</button>
		</li>
	</ul>
</nav>

<div
	id="tabbar-more"
	popover="auto"
	class="mx-auto mt-auto mb-0 w-full max-w-lg rounded-t-(--radius-sheet) border border-line-1 bg-surface-2 p-2 pb-[calc(var(--safe-area-bottom)+0.5rem)] text-fg-1 shadow-(--shadow-float) sm:hidden"
>
	<ul class="flex flex-col gap-0.5">
		{#each split.overflow as space (space.id)}
			<li>
				<a
					href={spaceHref(space)}
					onclick={close}
					aria-current={space.id === activeSpace ? 'page' : undefined}
					class="flex h-11 items-center gap-3 rounded-(--radius-m) px-3 text-body hover:bg-surface-3 aria-[current=page]:text-accent"
				>
					<Icon name={space.icon} size={20} />
					{space.label}
				</a>
			</li>
		{/each}
		<li>
			<a
				href="/settings"
				onclick={close}
				aria-current={settingsActive ? 'page' : undefined}
				class="flex h-11 items-center gap-3 rounded-(--radius-m) px-3 text-body hover:bg-surface-3 aria-[current=page]:text-accent"
			>
				<Icon name="settings" size={20} />
				{strings.nav.settings}
			</a>
		</li>
	</ul>
</div>
