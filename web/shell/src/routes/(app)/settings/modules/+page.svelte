<!--
	Settings, Modules (task P1.8): Installed and Available.
	- Available (from the catalog, admin only): name, description, size, permissions. "Enable"
	  confirms the permissions, then shows progress from `shell.modules` events, with a Beacon
	  when the module is running.
	- Installed (from the manifest): version, state, health, logs, Restart, and Disable with
	  "Also delete data".
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { errorInfo } from '@platform/web-sdk';
	import { Badge, Button, Card, EmptyState, ErrorState, Skeleton, StatusDot } from '@platform/ui';
	import { formatBytes } from '@platform/ui/format';
	import { api } from '$lib/api/client';
	import { events } from '$lib/api/events';
	import type { CatalogEntry, CatalogIndex, ModuleInfo, ModuleProgress } from '$lib/api/generated';
	import type { ModuleLogsResponse } from '$lib/api/types';
	import { fireBeacon } from '$lib/shell/host-object';
	import { loadManifest, shell } from '$lib/shell/manifest.svelte';
	import { confirm, toast } from '$lib/shell/overlays.svelte';
	import { strings } from '$lib/shell/strings';

	const s = strings.modules;

	const isAdmin = $derived(shell.user?.role === 'admin');
	const installed = $derived(shell.manifest?.modules ?? []);

	let catalog: CatalogIndex | null = $state(null);
	let catalogError: unknown = $state(null);
	let catalogLoading = $state(false);

	const available = $derived(
		((catalog as CatalogIndex | null)?.modules ?? []).filter((e: CatalogIndex['modules'][number]) => !installed.some((m) => m.id === e.id))
	);

	/** Progress from `shell.modules`, by module id, while an enable or disable runs. */
	let progress: Record<string, ModuleProgress> = $state({});
	/** Module ids whose card should fire the Beacon when they reach running. */
	const awaitingRun = new Set<string>();
	const cards = new Map<string, HTMLElement>();

	let logs: Record<string, { lines: string[] | null; error: unknown; open: boolean }> = $state({});
	let busy: Record<string, boolean> = $state({});

	// The disable dialog.
	let disableTarget: ModuleInfo | null = $state(null);
	let purge = $state(false);
	let disableDialog: HTMLDialogElement | null = $state(null);

	function loadCatalog() {
		if (!isAdmin) return;
		catalogLoading = true;
		catalogError = null;
		api<CatalogIndex>('/shell/catalog')
			.then((c) => (catalog = c))
			.catch((e: unknown) => (catalogError = e))
			.finally(() => (catalogLoading = false));
	}

	function cardRef(node: HTMLElement, id: string) {
		cards.set(id, node);
		return {
			update(next: string) {
				cards.delete(id);
				id = next;
				cards.set(id, node);
			},
			destroy() {
				if (cards.get(id) === node) cards.delete(id);
			}
		};
	}

	onMount(() => {
		loadCatalog();
		return events.on('shell.modules', (data) => {
			const p = data as ModuleProgress;
			if (!p || typeof p.id !== 'string') return;
			progress = { ...progress, [p.id]: p };
			if (p.state === 'running' && awaitingRun.has(p.id)) {
				awaitingRun.delete(p.id);
				const name = nameOf(p.id);
				toast({ message: s.enabled(name), tone: 'success' });
				void loadManifest()
					.catch(() => {})
					.then(() => {
						const el = cards.get(p.id);
						if (el) fireBeacon(el);
					});
				clearProgress(p.id, 1500);
			} else if (p.state === 'failed' || p.state === 'crashed') {
				if (awaitingRun.delete(p.id)) toast({ message: p.message ?? s.enableFailed(nameOf(p.id)), tone: 'error' });
				void loadManifest().catch(() => {});
				clearProgress(p.id, 4000);
			} else if (p.state === 'available') {
				void loadManifest().catch(() => {});
				clearProgress(p.id, 0);
			}
		});
	});

	function clearProgress(id: string, afterMs: number) {
		setTimeout(() => {
			const { [id]: _done, ...rest } = progress;
			progress = rest;
		}, afterMs);
	}

	function nameOf(id: string): string {
		return (
			installed.find((m) => m.id === id)?.name ?? catalog?.modules.find((m) => m.id === id)?.name ?? id
		);
	}

	function packSize(e: CatalogEntry): number | null {
		const sizes = Object.values(e.targets)
			.map((t) => t?.size)
			.filter((n): n is number => typeof n === 'number');
		return sizes.length ? Math.max(...sizes) : null;
	}

	function permissionLabels(e: CatalogEntry): string[] {
		return e.permissions.map((p) => strings.permissions[p] ?? p);
	}

	async function enable(e: CatalogEntry) {
		const perms = permissionLabels(e);
		const ok = await confirm({
			title: s.enableTitle(e.name),
			body: perms.length ? s.enableBody : s.enableBodyNone,
			items: perms,
			confirmLabel: s.enable
		});
		if (!ok) return;
		busy = { ...busy, [e.id]: true };
		awaitingRun.add(e.id);
		progress = { ...progress, [e.id]: { id: e.id, state: 'installing', progress: null, message: null } };
		try {
			await api(`/shell/modules/${encodeURIComponent(e.id)}`, { method: 'PUT' });
		} catch (err) {
			awaitingRun.delete(e.id);
			clearProgress(e.id, 0);
			toast({ title: s.enableFailed(e.name), message: errorInfo(err).message, tone: 'error' });
		} finally {
			busy = { ...busy, [e.id]: false };
		}
	}

	function askDisable(m: ModuleInfo) {
		disableTarget = m;
		purge = false;
		disableDialog?.showModal();
	}

	async function doDisable() {
		const m = disableTarget;
		disableDialog?.close();
		if (!m) return;
		busy = { ...busy, [m.id]: true };
		try {
			await api(`/shell/modules/${encodeURIComponent(m.id)}`, { method: 'DELETE', query: { purge } });
			toast({ message: s.disabled(m.name), tone: 'neutral' });
			await loadManifest().catch(() => {});
			loadCatalog();
		} catch (err) {
			toast({ message: errorInfo(err).message, tone: 'error' });
		} finally {
			busy = { ...busy, [m.id]: false };
			disableTarget = null;
		}
	}

	async function restart(m: ModuleInfo) {
		busy = { ...busy, [m.id]: true };
		try {
			await api(`/shell/modules/${encodeURIComponent(m.id)}/restart`, { method: 'POST' });
			toast({ message: s.restarted(m.name) });
		} catch (err) {
			toast({ message: errorInfo(err).message, tone: 'error' });
		} finally {
			busy = { ...busy, [m.id]: false };
		}
	}

	function fetchLogs(id: string) {
		logs = { ...logs, [id]: { lines: logs[id]?.lines ?? null, error: null, open: true } };
		api<ModuleLogsResponse>(`/shell/modules/${encodeURIComponent(id)}/logs`)
			.then((r) => (logs = { ...logs, [id]: { lines: r.lines ?? [], error: null, open: true } }))
			.catch((error: unknown) => (logs = { ...logs, [id]: { lines: null, error, open: true } }));
	}

	function toggleLogs(id: string) {
		const l = logs[id];
		if (l?.open) logs = { ...logs, [id]: { ...l, open: false } };
		else fetchLogs(id);
	}

	function healthStatus(m: ModuleInfo): 'ok' | 'degraded' | 'down' {
		if (m.state === 'crashed' || m.state === 'failed') return 'down';
		return m.health;
	}

	function percent(p: ModuleProgress | undefined): number | null {
		return p?.progress == null ? null : Math.round(Math.min(1, Math.max(0, p.progress)) * 100);
	}
</script>

<svelte:head><title>{s.title}</title></svelte:head>

{#if shell.manifest?.flags.allow_unsigned}
	<div role="note" class="rounded-(--radius-l) border border-warn/40 bg-warn/10 p-4 text-warn">
		<p class="text-headline">{strings.unsigned.banner}</p>
		<p class="mt-1 text-footnote">{strings.unsigned.detail}</p>
	</div>
{/if}

<section aria-labelledby="installed-h" class="flex flex-col gap-3">
	<h2 id="installed-h" class="text-title-3 text-fg-1">{s.installed}</h2>
	{#if !isAdmin}
		<p class="text-footnote text-fg-3">{s.viewerNote}</p>
	{/if}
	{#if installed.length === 0}
		<Card><EmptyState compact title={s.noneInstalled} /></Card>
	{:else}
		<ul class="flex flex-col gap-3">
			{#each installed as m (m.id)}
				{@const p = progress[m.id]}
				{@const l = logs[m.id]}
				<li>
					<div use:cardRef={m.id} class="beacon rounded-(--radius-l)">
						<Card>
							<div class="flex flex-wrap items-start justify-between gap-3">
								<div class="min-w-0">
									<h3 class="flex items-center gap-2 text-headline text-fg-1">
										<StatusDot status={healthStatus(m)} title={m.last_error ?? undefined} />
										{m.name}
									</h3>
									<p class="mt-0.5 text-footnote text-fg-3 tabular-nums">
										{s.version}
										{m.version} · {strings.states[m.state] ?? m.state} · {strings.health[healthStatus(m)]}
									</p>
									{#if m.description}<p class="mt-1 text-body text-fg-2">{m.description}</p>{/if}
									{#if m.last_error}<p class="mt-1 text-footnote text-error">{m.last_error}</p>{/if}
									{#if p && p.state !== 'running'}
										<p class="mt-1 text-footnote text-fg-2" aria-live="polite">
											{strings.states[p.state] ?? p.state}{p.message ? `: ${p.message}` : ''}
										</p>
									{/if}
								</div>
								{#if isAdmin}
									<div class="flex flex-wrap gap-2">
										<Button size="s" variant="ghost" onclick={() => toggleLogs(m.id)}>
											{l?.open ? s.hideLogs : s.logs}
										</Button>
										<Button size="s" busy={busy[m.id]} onclick={() => restart(m)}>{s.restart}</Button>
										<Button size="s" variant="danger" busy={busy[m.id]} onclick={() => askDisable(m)}>
											{s.disable}
										</Button>
									</div>
								{/if}
							</div>
							{#if l?.open}
								<div class="mt-3 rounded-(--radius-m) border border-line-1 bg-surface-0">
									{#if l.error}
										<ErrorState compact error={l.error} onretry={() => fetchLogs(m.id)} />
									{:else if l.lines === null}
										<Skeleton lines={4} class="p-3" />
									{:else if l.lines.length === 0}
										<p class="p-3 text-footnote text-fg-3">{s.noLogs}</p>
									{:else}
										<pre
											class="max-h-80 overflow-auto p-3 font-mono text-caption text-fg-2"
											tabindex="0">{l.lines.join('\n')}</pre>
									{/if}
									<div class="flex justify-end border-t border-line-1 p-2">
										<Button size="s" variant="ghost" onclick={() => fetchLogs(m.id)}>{s.refresh}</Button>
									</div>
								</div>
							{/if}
						</Card>
					</div>
				</li>
			{/each}
		</ul>
	{/if}
</section>

{#if isAdmin}
	<section aria-labelledby="available-h" class="flex flex-col gap-3">
		<h2 id="available-h" class="text-title-3 text-fg-1">{s.available}</h2>
		{#if catalogError}
			<Card><ErrorState compact title={s.catalogFailed} error={catalogError} onretry={loadCatalog} /></Card>
		{:else if catalogLoading && !catalog}
			<Card><Skeleton lines={3} /></Card>
		{:else if available.length === 0}
			<Card><EmptyState compact title={s.noneAvailable} /></Card>
		{:else}
			<ul class="grid gap-3 md:grid-cols-2">
				{#each available as e (e.id)}
					{@const p = progress[e.id]}
					{@const pct = percent(p)}
					{@const size = packSize(e)}
					<li>
						<div use:cardRef={e.id} class="beacon h-full rounded-(--radius-l)">
							<Card class="flex h-full flex-col">
								<h3 class="flex items-center gap-2 text-headline text-fg-1">
									{e.name}
									{#if e.internal}<Badge>{s.internal}</Badge>{/if}
								</h3>
								<p class="mt-0.5 text-footnote text-fg-3 tabular-nums">
									{s.version}
									{e.version}{#if size !== null}
										· {s.size} {formatBytes(size)}{/if}
								</p>
								<p class="mt-2 text-body text-fg-2">{e.description}</p>
								<div class="mt-3">
									<p class="text-footnote text-fg-3">{s.permissions}</p>
									{#if e.permissions.length === 0}
										<p class="text-footnote text-fg-2">{s.noPermissions}</p>
									{:else}
										<ul class="mt-1 flex flex-wrap gap-1.5">
											{#each permissionLabels(e) as label (label)}
												<li><Badge tone="warn">{label}</Badge></li>
											{/each}
										</ul>
									{/if}
								</div>
								<div class="mt-auto flex items-center justify-between gap-3 pt-4">
									{#if p}
										<div class="flex min-w-0 flex-1 flex-col gap-1" aria-live="polite">
											<span class="text-footnote text-fg-2">
												{strings.states[p.state] ?? p.state}{pct !== null ? ` ${pct}%` : ''}{p.message ? `: ${p.message}` : ''}
											</span>
											<div
												class="h-1 overflow-hidden rounded-full bg-surface-3"
												role="progressbar"
												aria-label={s.enabling}
												aria-valuemin={0}
												aria-valuemax={100}
												aria-valuenow={pct ?? undefined}
											>
												<div
													class="h-full origin-left bg-accent transition-transform duration-(--duration-base)"
													style="transform: scaleX({(pct ?? 15) / 100})"
												></div>
											</div>
										</div>
									{:else}
										<span></span>
									{/if}
									<Button variant="primary" busy={busy[e.id] || !!p} onclick={() => enable(e)}>
										{p ? s.enabling : s.enable}
									</Button>
								</div>
							</Card>
						</div>
					</li>
				{/each}
			</ul>
		{/if}
	</section>
{/if}

<dialog
	bind:this={disableDialog}
	aria-labelledby="disable-title"
	class="m-auto w-[min(28rem,calc(100vw-2rem))] rounded-(--radius-sheet) border border-line-1 bg-surface-2 p-0 text-fg-1 shadow-(--shadow-float) backdrop:bg-black/50"
	onclose={() => (disableTarget = null)}
>
	{#if disableTarget}
		<form
			method="dialog"
			class="flex flex-col gap-4 p-5"
			onsubmit={(ev) => {
				ev.preventDefault();
				void doDisable();
			}}
		>
			<h2 id="disable-title" class="text-title-3">{s.disableTitle(disableTarget.name)}</h2>
			<p class="text-body text-fg-2">{s.disableBody}</p>
			<label class="flex items-start gap-3">
				<input type="checkbox" bind:checked={purge} class="mt-0.5 size-5 accent-(--error)" />
				<span>
					<span class="block text-body text-fg-1">{s.deleteData}</span>
					<span class="block text-footnote text-fg-3">{s.deleteDataHelp}</span>
				</span>
			</label>
			<div class="mt-2 flex justify-end gap-2">
				<Button variant="ghost" onclick={() => disableDialog?.close()}>{s.cancel}</Button>
				<Button type="submit" variant="danger">{s.disable}</Button>
			</div>
		</form>
	{/if}
</dialog>
