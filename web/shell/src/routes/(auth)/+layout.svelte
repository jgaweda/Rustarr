<script lang="ts">
	import type { Snippet } from 'svelte';
	import { strings } from '$lib/shell/strings';

	let { children }: { children: Snippet } = $props();
</script>

<main id="main-content" class="flex min-h-dvh items-center justify-center bg-surface-0 px-4 py-10">
	<div class="w-full max-w-sm">
		<p class="mb-6 text-center font-display text-title-2 text-fg-1">{strings.product}</p>
		<div class="beacon rounded-(--radius-sheet) border border-line-1 bg-surface-1 p-6">
			{@render children()}
		</div>
	</div>
</main>
