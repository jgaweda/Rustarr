<!--
	A static placeholder block shaped like the content it stands for. It does not shimmer:
	nothing loops (FE 6.1). Size it with classes, for example `h-8 w-24`.
	`lines` renders that many text-shaped bars instead.
-->
<script lang="ts">
	import { strings } from './strings';

	interface Props {
		lines?: number;
		class?: string;
		/** Announce "Loading" once for the group. Set false inside a larger labelled skeleton. */
		announce?: boolean;
	}

	let { lines = 0, class: klass = '', announce = true }: Props = $props();
</script>

{#if lines > 0}
	<div class="flex flex-col gap-2 {klass}" role={announce ? 'status' : undefined}>
		{#each { length: lines }, i}
			<span
				aria-hidden="true"
				class="block h-3 rounded-(--radius-s) bg-surface-2 {i === lines - 1 && lines > 1 ? 'w-3/5' : 'w-full'}"
			></span>
		{/each}
		{#if announce}<span class="sr-only">{strings.loading}</span>{/if}
	</div>
{:else}
	<span class="block rounded-(--radius-s) bg-surface-2 {klass}" role={announce ? 'status' : undefined}>
		{#if announce}<span class="sr-only">{strings.loading}</span>{/if}
	</span>
{/if}
