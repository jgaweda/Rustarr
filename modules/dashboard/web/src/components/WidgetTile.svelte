<!--
	One grid cell: mounts another module's widget through the host (FE 8) and shows a small
	error tile when loading, mounting or updating fails. A widget runs on its own Svelte
	runtime, so a Svelte error boundary here could not catch it; the try/catch around the
	host calls is the boundary.
-->
<script lang="ts">
	import { host } from '@platform/web-sdk';
	import { untrack } from 'svelte';
	import { t } from '../strings';
	import type { WidgetSize } from '../types';

	interface Props {
		widgetId: string;
		size: WidgetSize;
		config: unknown;
		title: string;
	}

	let { widgetId, size, config, title }: Props = $props();

	type Handle = { update(p: { size: WidgetSize; config: unknown }): void; destroy(): void };

	let target: HTMLDivElement | undefined = $state();
	let error: string | null = $state(null);
	let attempt = $state(0);
	// Not reactive on purpose: the update effect must not re-run when the handle arrives.
	let handle: Handle | null = null;

	function describe(e: unknown): string {
		if (e && typeof e === 'object' && 'code' in e && typeof e.code === 'string') return e.code;
		return e instanceof Error ? e.message : String(e);
	}

	// Mount once per widget id (and per retry); destroy on change or teardown.
	$effect(() => {
		const id = widgetId;
		const el = target;
		void attempt;
		if (!el) return;
		let cancelled = false;
		(async () => {
			try {
				const props = untrack(() => ({ size, config }));
				const h: Handle = await host().widgets.mount(id, el, props);
				if (cancelled) {
					h.destroy();
					return;
				}
				handle = h;
				// Props may have changed while the widget chunk was loading.
				const now = untrack(() => ({ size, config }));
				if (now.size !== props.size || now.config !== props.config) h.update(now);
			} catch (e) {
				if (!cancelled) error = describe(e);
			}
		})();
		return () => {
			cancelled = true;
			try {
				handle?.destroy();
			} catch {
				// A widget that throws on destroy must not break the dashboard.
			}
			handle = null;
		};
	});

	// Resize or config change: tell the mounted widget.
	$effect(() => {
		const p = { size, config };
		if (!handle) return;
		try {
			handle.update(p);
		} catch (e) {
			error = describe(e);
		}
	});
</script>

{#if error}
	<div class="error" role="alert">
		<span class="title">{title}</span>
		<span class="msg">{t.widgetFailed}</span>
		<code>{error}</code>
		<!-- Clearing the error re-renders the mount point, which re-runs the mount effect. -->
		<button
			type="button"
			onclick={() => {
				error = null;
				attempt++;
			}}>{t.retry}</button
		>
	</div>
{:else}
	<div class="mount" bind:this={target}></div>
{/if}

<style>
	.mount {
		width: 100%;
		height: 100%;
		min-width: 0;
		min-height: 0;
	}
	.error {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 4px;
		height: 100%;
		padding: 12px;
		box-sizing: border-box;
		border: 1px solid var(--error, #c44);
		border-radius: var(--radius-m, 8px);
		background: var(--bg-1);
		color: var(--text-2);
		font-size: 0.8125rem;
		overflow: hidden;
	}
	.title {
		color: var(--text-1);
		font-weight: 600;
	}
	code {
		color: var(--text-3);
		font-size: 0.75rem;
	}
	button {
		margin-top: auto;
		background: none;
		border: 1px solid var(--line-2);
		border-radius: var(--radius-s, 6px);
		color: var(--text-1);
		padding: 2px 8px;
		cursor: pointer;
	}
</style>
