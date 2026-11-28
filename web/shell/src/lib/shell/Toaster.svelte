<script lang="ts">
	import { fly } from '$lib/motion/motion';
	import Icon from './Icon.svelte';
	import { dismissToast, overlays } from './overlays.svelte';
	import { strings } from './strings';

	const tone: Record<string, string> = {
		neutral: 'border-line-2',
		success: 'border-ok/40',
		warn: 'border-warn/50',
		error: 'border-error/50'
	};
</script>

<div
	class="pointer-events-none fixed inset-x-0 bottom-[calc(var(--tabbar-h)+var(--safe-area-bottom)+0.5rem)] z-(--z-toast) flex flex-col items-center gap-2 px-4 sm:right-4 sm:bottom-4 sm:left-auto sm:items-end"
	role="region"
	aria-live="polite"
	aria-label={strings.overlays.notifications}
>
	{#each overlays.toasts as t (t.id)}
		<div
			transition:fly={{ y: 8 }}
			role={t.tone === 'error' ? 'alert' : 'status'}
			class="pointer-events-auto flex w-full max-w-sm items-start gap-3 rounded-(--radius-l) border bg-surface-2 p-3 text-fg-1 shadow-(--shadow-float) {tone[t.tone]}"
		>
			<div class="min-w-0 flex-1">
				{#if t.title}<p class="text-headline">{t.title}</p>{/if}
				<p class="text-body text-fg-2">{t.message}</p>
			</div>
			<button
				type="button"
				class="-m-1 flex size-8 shrink-0 items-center justify-center rounded-(--radius-s) text-fg-3 hover:bg-surface-3 hover:text-fg-1"
				onclick={() => dismissToast(t.id)}
			>
				<Icon name="x" size={16} />
				<span class="sr-only">{strings.overlays.dismiss}</span>
			</button>
		</div>
	{/each}
</div>
