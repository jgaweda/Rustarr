<!--
	The module's page (RouteSpec page key `main`). Handles the five data states: loading,
	empty, error, stale and ready (FE 7). The reset button is shown to admins only.
-->
<script lang="ts">
	import { can, confirm, errorInfo, toast, type PageProps } from '@platform/web-sdk';
	import { Button, Card, EmptyState, ErrorState, Skeleton } from '@platform/ui';
	import { formatDateTime, formatNumber, formatRelative } from '@platform/ui/format';
	import { MODULE_ID, resetSummary, summaryQuery } from '../api';
	import { strings } from '../strings';

	// The page takes no params or views; the props are part of the contract all the same.
	let props: PageProps = $props();
	void props;

	const summary = summaryQuery();
	const q = $derived(summary.current);
	const isAdmin = can('admin');

	let resetting = $state(false);

	// Relative times move on without new data.
	let now = $state(Date.now());
	$effect(() => {
		const t = setInterval(() => (now = Date.now()), 30_000);
		return () => clearInterval(t);
	});

	async function onReset() {
		const ok = await confirm({
			title: strings.resetTitle,
			body: strings.resetBody,
			confirmLabel: strings.reset,
			danger: true
		});
		if (!ok) return;
		resetting = true;
		try {
			await resetSummary();
			toast({ message: strings.resetDone, tone: 'success' });
			await summary.refresh();
		} catch (e) {
			toast({ title: strings.resetFailed, message: errorInfo(e).message, tone: 'error' });
		} finally {
			resetting = false;
		}
	}
</script>

<div class="flex flex-col gap-4">
	<header class="flex flex-wrap items-start justify-between gap-3">
		<div class="min-w-0">
			<h1 class="text-title-1 text-fg-1">{strings.title}</h1>
			<p class="mt-1 text-body text-fg-2">{strings.subtitle}</p>
		</div>
		{#if isAdmin}
			<Button variant="secondary" busy={resetting} disabled={!q.data} onclick={onReset}>
				{strings.reset}
			</Button>
		{/if}
	</header>

	{#if q.data === undefined && q.error}
		<Card>
			<ErrorState error={q.error} onretry={() => void summary.refresh()} context={{ module: MODULE_ID }} />
		</Card>
	{:else if q.data === undefined}
		<div class="grid gap-4 sm:grid-cols-3" aria-busy="true">
			{#each [0, 1, 2] as i (i)}
				<Card>
					<Skeleton class="h-3 w-20" announce={i === 0} />
					<Skeleton class="mt-3 h-8 w-24" announce={false} />
				</Card>
			{/each}
		</div>
	{:else if q.data === null}
		<Card>
			<EmptyState title={strings.emptyTitle} body={strings.emptyBody} />
		</Card>
	{:else}
		{#if q.stale}
			<p role="status" class="rounded-(--radius-m) border border-warn/40 bg-warn/10 px-4 py-2 text-footnote text-warn">
				{q.updatedAt ? strings.stale(formatRelative(q.updatedAt, { now })) : strings.staleUnknown}
			</p>
		{:else if q.error}
			<p role="status" class="rounded-(--radius-m) border border-warn/40 bg-warn/10 px-4 py-2 text-footnote text-warn">
				{strings.refreshFailed}
			</p>
		{/if}

		<div class="grid gap-4 sm:grid-cols-3">
			<Card>
				<p class="text-footnote text-fg-3">{strings.total}</p>
				<p class="mt-1 text-metric text-fg-1 tabular-nums">{formatNumber(q.data.total)}</p>
			</Card>
			<Card>
				<p class="text-footnote text-fg-3">{strings.lastMinute}</p>
				<p class="mt-1 text-metric text-fg-1 tabular-nums">{formatNumber(q.data.last_minute)}</p>
			</Card>
			<Card>
				<p class="text-footnote text-fg-3">{strings.lastSample}</p>
				{#if q.data.last_at}
					<p class="mt-1 text-metric-s text-fg-1 tabular-nums" title={formatDateTime(q.data.last_at)}>
						{formatRelative(q.data.last_at, { now })}
					</p>
				{:else}
					<p class="mt-1 text-metric-s text-fg-2">{strings.never}</p>
				{/if}
			</Card>
		</div>
	{/if}
</div>
