<!--
	The Home page (FE 8). A 12 / 6 / 2 column grid of other modules' widgets with an edit
	mode: add (gallery grouped by module), remove, resize, move earlier / later, save, reset.
	The server keeps tiles of disabled modules hidden in storage; this page never sees them.
-->
<script lang="ts">
	import { host, type PageProps } from '@platform/web-sdk';
	import { onMount } from 'svelte';
	import { getLayout, listWidgets, resetLayout, saveLayout } from '../api';
	import WidgetTile from '../components/WidgetTile.svelte';
	import { t } from '../strings';
	import type { LayoutItem, WidgetInfo, WidgetSize } from '../types';

	let _props: PageProps = $props();

	/** A layout item with a client-only key, so tiles keep their mount while reordering. */
	type Tile = LayoutItem & { key: number };

	let nextKey = 1;
	const keyed = (items: LayoutItem[]): Tile[] => items.map((i) => ({ ...i, key: nextKey++ }));

	let items: Tile[] = $state([]);
	let isDefault = $state(false);
	let widgets: WidgetInfo[] = $state([]);
	let loading = $state(true);
	let loadError: string | null = $state(null);

	let editing = $state(false);
	let draft: Tile[] = $state([]);
	let saving = $state(false);
	let saveError: string | null = $state(null);
	let galleryOpen = $state(false);
	let resetArmed = $state(false);

	const byId = $derived(new Map(widgets.map((w) => [w.id, w])));
	const shown = $derived(editing ? draft : items);
	const groups = $derived.by(() => {
		const m = new Map<string, WidgetInfo[]>();
		for (const w of widgets) m.set(w.module, [...(m.get(w.module) ?? []), w]);
		return [...m.entries()];
	});

	function describe(e: unknown): string {
		if (e && typeof e === 'object' && 'message' in e && typeof e.message === 'string') {
			const code = 'code' in e && typeof e.code === 'string' ? ` (${e.code})` : '';
			return e.message + code;
		}
		return String(e);
	}

	async function load() {
		loading = true;
		loadError = null;
		try {
			const [layout, list] = await Promise.all([getLayout(), listWidgets()]);
			items = keyed(layout.items);
			isDefault = layout.is_default;
			widgets = list.items;
		} catch (e) {
			loadError = describe(e);
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		void load();
		// A module was enabled or disabled: its widgets appear or disappear. Not while editing,
		// so the draft is not thrown away.
		const off: unknown = host().events.on('shell.manifest', () => {
			if (!editing) void load();
		});
		return () => {
			if (typeof off === 'function') off();
		};
	});

	function startEdit() {
		draft = items.map((i) => ({ ...i }));
		saveError = null;
		resetArmed = false;
		editing = true;
	}

	function cancelEdit() {
		editing = false;
		galleryOpen = false;
		resetArmed = false;
	}

	function move(index: number, by: -1 | 1) {
		const to = index + by;
		if (to < 0 || to >= draft.length) return;
		const next = [...draft];
		[next[index], next[to]] = [next[to], next[index]];
		draft = next;
	}

	function remove(index: number) {
		draft = draft.filter((_, i) => i !== index);
	}

	function resize(index: number, size: WidgetSize) {
		draft = draft.map((it, i) => (i === index ? { ...it, size } : it));
	}

	/** The gallery adds with `config: null`; the server rejects the same widget + config twice. */
	const placed = (id: string) => draft.some((d) => d.widget_id === id && d.config == null);

	function add(w: WidgetInfo) {
		if (placed(w.id)) return;
		draft = [...draft, { widget_id: w.id, size: w.default_size, config: null, key: nextKey++ }];
		galleryOpen = false;
	}

	async function save() {
		saving = true;
		saveError = null;
		try {
			const sent = draft;
			const res = await saveLayout(sent.map(({ key: _key, ...item }) => item));
			// Keep the keys (and so the mounted widgets) when the server returned the same list.
			items =
				res.items.length === sent.length && res.items.every((r, i) => r.widget_id === sent[i].widget_id)
					? res.items.map((r, i) => ({ ...r, key: sent[i].key }))
					: keyed(res.items);
			isDefault = res.is_default;
			editing = false;
			galleryOpen = false;
		} catch (e) {
			saveError = `${t.saveFailed} ${describe(e)}`;
		} finally {
			saving = false;
		}
	}

	async function reset() {
		if (!resetArmed) {
			resetArmed = true;
			return;
		}
		resetArmed = false;
		saving = true;
		saveError = null;
		try {
			await resetLayout();
			editing = false;
			galleryOpen = false;
			await load();
		} catch (e) {
			saveError = `${t.saveFailed} ${describe(e)}`;
		} finally {
			saving = false;
		}
	}
</script>

<section class="home" aria-busy={loading}>
	<header>
		<h1>{t.title}</h1>
		<div class="actions">
			{#if editing}
				<button type="button" onclick={() => (galleryOpen = !galleryOpen)} aria-expanded={galleryOpen}>
					{t.add}
				</button>
				<button type="button" class:armed={resetArmed} onclick={reset} disabled={saving}>
					{resetArmed ? t.resetConfirm : t.reset}
				</button>
				<button type="button" onclick={cancelEdit} disabled={saving}>{t.cancel}</button>
				<button type="button" class="primary" onclick={save} disabled={saving}>
					{saving ? t.saving : t.save}
				</button>
			{:else if !loading && !loadError}
				<button type="button" onclick={startEdit}>{t.edit}</button>
			{/if}
		</div>
	</header>

	{#if saveError}
		<p class="banner" role="alert">{saveError}</p>
	{/if}

	{#if editing && galleryOpen}
		<div class="gallery" role="dialog" aria-label={t.gallery}>
			<h2>{t.gallery}</h2>
			{#each groups as [module, list] (module)}
				<div class="group">
					<h3>{module}</h3>
					<ul>
						{#each list as w (w.id)}
							<li>
								<button type="button" disabled={placed(w.id)} onclick={() => add(w)}>
									<span>{w.title}</span>
									<small>{w.sizes.join(' ')}</small>
								</button>
							</li>
						{/each}
					</ul>
				</div>
			{:else}
				<p>{t.galleryEmpty}</p>
			{/each}
		</div>
	{/if}

	{#if loadError}
		<div class="state" role="alert">
			<p>{t.loadFailed} {loadError}</p>
			<button type="button" onclick={load}>{t.retry}</button>
		</div>
	{:else if !loading && shown.length === 0}
		<p class="state">{t.empty}</p>
	{:else}
		<div class="wrap">
			<ol class="grid" class:editing>
				{#each shown as item, i (item.key)}
					{@const info = byId.get(item.widget_id)}
					<li class="cell size-{item.size}">
						<WidgetTile
							widgetId={item.widget_id}
							size={item.size}
							config={item.config}
							title={info?.title ?? item.widget_id}
						/>
						{#if editing}
							<div class="controls">
								<span class="name">{info?.title ?? item.widget_id}</span>
								<label>
									<span class="sr">{t.size}</span>
									<select
										value={item.size}
										onchange={(e) => resize(i, e.currentTarget.value as WidgetSize)}
									>
										{#each info?.sizes ?? [item.size] as s (s)}
											<option value={s}>{s}</option>
										{/each}
									</select>
								</label>
								<button type="button" aria-label={t.earlier} title={t.earlier} disabled={i === 0} onclick={() => move(i, -1)}>&larr;</button>
								<button type="button" aria-label={t.later} title={t.later} disabled={i === shown.length - 1} onclick={() => move(i, 1)}>&rarr;</button>
								<button type="button" aria-label={t.remove} title={t.remove} onclick={() => remove(i)}>&times;</button>
							</div>
						{/if}
					</li>
				{/each}
			</ol>
		</div>
		{#if isDefault && !editing}
			<p class="note">{t.defaultNote}</p>
		{/if}
	{/if}
</section>

<style>
	.home {
		display: flex;
		flex-direction: column;
		gap: 16px;
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}
	h1 {
		margin: 0;
		font-size: 1.25rem;
		color: var(--text-1);
	}
	.actions {
		display: flex;
		gap: 8px;
		flex-wrap: wrap;
	}
	button {
		background: var(--bg-2);
		color: var(--text-1);
		border: 1px solid var(--line-1);
		border-radius: var(--radius-s, 6px);
		padding: 4px 10px;
		font: inherit;
		cursor: pointer;
	}
	button:disabled {
		opacity: 0.5;
		cursor: default;
	}
	button.primary {
		background: var(--accent);
		color: var(--on-accent);
		border-color: transparent;
	}
	button.armed {
		border-color: var(--warn);
		color: var(--warn);
	}
	.banner {
		margin: 0;
		padding: 8px 12px;
		border-radius: var(--radius-s, 6px);
		border: 1px solid var(--error);
		color: var(--text-1);
		background: var(--bg-1);
	}
	.state,
	.note {
		color: var(--text-2);
	}
	.note {
		font-size: 0.75rem;
		color: var(--text-3);
		margin: 0;
	}

	/* The grid (FE 8): 12 / 6 / 2 columns by the width the shell gives the page. */
	.wrap {
		container-type: inline-size;
	}
	.grid {
		list-style: none;
		margin: 0;
		padding: 0;
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		grid-auto-rows: 88px;
		grid-auto-flow: dense;
		gap: 12px;
	}
	.cell {
		position: relative;
		min-width: 0;
		min-height: 0;
	}
	.size-S {
		grid-column: span 3;
		grid-row: span 2;
	}
	.size-M {
		grid-column: span 6;
		grid-row: span 2;
	}
	.size-L {
		grid-column: span 6;
		grid-row: span 4;
	}
	.size-XL {
		grid-column: span 12;
		grid-row: span 4;
	}
	/* Tablet: 6 columns; wider sizes clamp to the grid width. */
	@container (max-width: 1023px) {
		.grid {
			grid-template-columns: repeat(6, minmax(0, 1fr));
		}
		.size-XL {
			grid-column: span 6;
		}
	}
	/* Phone: 2 columns; every size spans the full width. */
	@container (max-width: 639px) {
		.grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
		.size-S,
		.size-M,
		.size-L,
		.size-XL {
			grid-column: span 2;
		}
	}

	.grid.editing .cell {
		outline: 1px dashed var(--line-2);
		outline-offset: 2px;
		border-radius: var(--radius-m, 8px);
	}
	.controls {
		position: absolute;
		inset: auto 4px 4px 4px;
		display: flex;
		align-items: center;
		gap: 4px;
		padding: 4px;
		border-radius: var(--radius-s, 6px);
		background: var(--bg-3);
		box-shadow: var(--shadow-float);
	}
	.controls .name {
		flex: 1;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		color: var(--text-2);
		font-size: 0.75rem;
	}
	.controls button {
		padding: 0 6px;
	}
	select {
		background: var(--bg-2);
		color: var(--text-1);
		border: 1px solid var(--line-1);
		border-radius: var(--radius-s, 6px);
		font: inherit;
	}
	.sr {
		position: absolute;
		width: 1px;
		height: 1px;
		overflow: hidden;
		clip: rect(0 0 0 0);
		white-space: nowrap;
	}

	.gallery {
		padding: 12px 16px;
		border: 1px solid var(--line-1);
		border-radius: var(--radius-l, 12px);
		background: var(--bg-1);
		box-shadow: var(--shadow-float);
	}
	.gallery h2 {
		margin: 0 0 8px;
		font-size: 1rem;
		color: var(--text-1);
	}
	.gallery h3 {
		margin: 8px 0 4px;
		font-size: 0.75rem;
		text-transform: uppercase;
		color: var(--text-3);
	}
	.gallery ul {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
	}
	.gallery li button {
		display: flex;
		gap: 8px;
		align-items: baseline;
	}
	.gallery small {
		color: var(--text-3);
		font-variant-numeric: tabular-nums;
	}
</style>
