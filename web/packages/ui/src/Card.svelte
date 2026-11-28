<!--
	A surface for grouped content. Tonal elevation: --bg-1 plus a --line-1 hairline.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title?: string;
		subtitle?: string;
		/** Heading level of the title. Default 2. */
		level?: 2 | 3 | 4;
		padded?: boolean;
		as?: 'section' | 'div' | 'article';
		class?: string;
		actions?: Snippet;
		children?: Snippet;
	}

	let {
		title,
		subtitle,
		level = 2,
		padded = true,
		as = 'section',
		class: klass = '',
		actions,
		children
	}: Props = $props();
</script>

<svelte:element
	this={as}
	class="rounded-(--radius-l) border border-line-1 bg-surface-1 text-fg-1 {padded ? 'p-4' : ''} {klass}"
>
	{#if title || subtitle || actions}
		<header class="mb-3 flex items-start justify-between gap-3">
			<div class="min-w-0">
				{#if title}
					<svelte:element this={`h${level}`} class="truncate text-headline text-fg-1">{title}</svelte:element>
				{/if}
				{#if subtitle}
					<p class="mt-0.5 text-footnote text-fg-3">{subtitle}</p>
				{/if}
			</div>
			{#if actions}
				<div class="flex shrink-0 items-center gap-2">{@render actions()}</div>
			{/if}
		</header>
	{/if}
	{@render children?.()}
</svelte:element>
