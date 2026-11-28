<!--
	What is empty and how to set it up. Use for the "empty" data state.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		title: string;
		body?: string;
		/** Heading level. Default 2. */
		level?: 1 | 2 | 3;
		compact?: boolean;
		class?: string;
		icon?: Snippet;
		action?: Snippet;
	}

	let { title, body, level = 2, compact = false, class: klass = '', icon, action }: Props = $props();
</script>

<div
	class="flex flex-col items-center justify-center text-center {compact ? 'gap-1 p-3' : 'gap-3 px-6 py-12'} {klass}"
>
	{#if icon}
		<div class="text-fg-3" aria-hidden="true">{@render icon()}</div>
	{/if}
	<svelte:element this={`h${level}`} class="{compact ? 'text-callout' : 'text-title-3'} text-fg-1">
		{title}
	</svelte:element>
	{#if body}
		<p class="max-w-prose {compact ? 'text-footnote' : 'text-body'} text-fg-2">{body}</p>
	{/if}
	{#if action}
		<div class="mt-2 flex flex-wrap items-center justify-center gap-2">{@render action()}</div>
	{/if}
</div>
