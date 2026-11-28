<!--
	Button: primary, secondary, ghost, danger; sizes s and m. Renders a link when `href` is set.
	Size m is 40px tall (the pointer hit target); on touch devices it grows to 44px.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';

	type Variant = 'primary' | 'secondary' | 'ghost' | 'danger';

	interface Props extends Omit<HTMLButtonAttributes, 'class' | 'children'> {
		variant?: Variant;
		size?: 's' | 'm';
		href?: string;
		/** Shows a busy state and blocks clicks. */
		busy?: boolean;
		class?: string;
		children?: Snippet;
		/** Bind to reach the element, for example to fire a beacon on it. */
		element?: HTMLElement | null;
	}

	let {
		variant = 'secondary',
		size = 'm',
		href,
		busy = false,
		disabled = false,
		type = 'button',
		class: klass = '',
		children,
		element = $bindable(null),
		...rest
	}: Props = $props();

	const variants: Record<Variant, string> = {
		primary: 'bg-accent text-on-accent hover:brightness-110 active:brightness-95',
		secondary: 'border border-line-2 bg-surface-2 text-fg-1 hover:bg-surface-3',
		ghost: 'text-fg-2 hover:bg-surface-2 hover:text-fg-1',
		danger: 'bg-error text-on-accent hover:brightness-110 active:brightness-95'
	};

	const sizes = {
		s: 'h-8 px-3 text-footnote',
		m: 'h-10 px-4 text-callout pointer-coarse:h-11'
	};

	const classes = $derived(
		[
			'inline-flex items-center justify-center gap-2 rounded-(--radius-m) font-medium whitespace-nowrap select-none',
			'transition-[background-color,color,filter,opacity] duration-(--duration-fast) ease-(--ease-standard)',
			'disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50',
			variants[variant],
			sizes[size],
			busy ? 'cursor-progress' : '',
			klass
		].join(' ')
	);
</script>

{#if href && !disabled}
	<a bind:this={element} {href} class={classes} aria-busy={busy || undefined}>
		{@render children?.()}
	</a>
{:else}
	<button
		bind:this={element}
		{type}
		class={classes}
		disabled={disabled || busy}
		aria-busy={busy || undefined}
		{...rest}
	>
		{@render children?.()}
	</button>
{/if}
