<!--
	Dashboard widget `{{id}}.summary`. Renders in sizes S and M, shows its own skeleton, and
	never throws: setup errors and render errors both end in a small error tile.
	The dashboard draws the tile frame; this fills it.
-->
<script lang="ts">
	import type { LiveQuery, WidgetProps } from '@platform/web-sdk';
	import { Skeleton } from '@platform/ui';
	import { formatNumber, formatRelative } from '@platform/ui/format';
	import { summaryQuery } from '../api';
	import type { Summary } from '../generated/Summary';
	import { strings } from '../strings';

	let { size }: WidgetProps = $props();

	let summary: LiveQuery<Summary> | null = null;
	let setupError: unknown = null;
	try {
		summary = summaryQuery();
	} catch (e) {
		setupError = e;
		console.error(e);
	}

	const q = $derived(summary?.current ?? null);
	const wide = $derived(size !== 'S');
</script>

{#snippet errorTile()}
	<div class="flex h-full flex-col justify-center p-3" role="alert">
		<p class="text-footnote text-fg-3">{strings.title}</p>
		<p class="mt-1 text-callout text-error">{strings.widgetError}</p>
	</div>
{/snippet}

<svelte:boundary onerror={(e) => console.error(e)}>
	{#if setupError || !q || (q.data === undefined && q.error)}
		{@render errorTile()}
	{:else}
		<div class="flex h-full flex-col justify-between gap-2 p-3">
			<p class="truncate text-footnote text-fg-3">{strings.title}</p>
			{#if q.data === undefined}
				<div class="flex gap-6">
					<Skeleton class="h-8 w-16" />
					{#if wide}<Skeleton class="h-8 w-16" announce={false} />{/if}
				</div>
			{:else if q.data === null}
				<p class="text-callout text-fg-2">{strings.widgetEmpty}</p>
			{:else}
				<div class="flex items-end gap-6">
					<div>
						<p class="text-metric text-fg-1 tabular-nums">{formatNumber(q.data.total)}</p>
						<p class="text-caption text-fg-3">{strings.total}</p>
					</div>
					{#if wide}
						<div>
							<p class="text-metric-s text-fg-1 tabular-nums">{formatNumber(q.data.last_minute)}</p>
							<p class="text-caption text-fg-3">{strings.lastMinute}</p>
						</div>
						{#if q.data.last_at}
							<p class="ml-auto text-footnote text-fg-3 tabular-nums">{formatRelative(q.data.last_at)}</p>
						{/if}
					{/if}
				</div>
			{/if}
		</div>
	{/if}

	{#snippet failed()}
		{@render errorTile()}
	{/snippet}
</svelte:boundary>
