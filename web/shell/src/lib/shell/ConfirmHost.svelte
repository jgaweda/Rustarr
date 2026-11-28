<!--
	The one confirm dialog (host object `confirm`). A native <dialog> opened with showModal, so
	focus is trapped and Escape cancels.
-->
<script lang="ts">
	import { Button } from '@platform/ui';
	import { overlays, settleConfirm } from './overlays.svelte';
	import { strings } from './strings';

	let dialog: HTMLDialogElement | null = $state(null);
	const req = $derived(overlays.confirm);

	$effect(() => {
		if (!dialog) return;
		if (req && !dialog.open) dialog.showModal();
		if (!req && dialog.open) dialog.close();
	});

	function answer(ok: boolean) {
		settleConfirm(ok);
	}
</script>

<dialog
	bind:this={dialog}
	aria-labelledby="pf-confirm-title"
	class="m-auto w-[min(28rem,calc(100vw-2rem))] rounded-(--radius-sheet) border border-line-1 bg-surface-2 p-0 text-fg-1 shadow-(--shadow-float) backdrop:bg-black/50"
	oncancel={(e) => {
		e.preventDefault();
		answer(false);
	}}
>
	{#if req}
		<form
			method="dialog"
			class="flex flex-col gap-4 p-5"
			onsubmit={(e) => {
				e.preventDefault();
				answer(true);
			}}
		>
			<h2 id="pf-confirm-title" class="text-title-3">{req.opts.title}</h2>
			{#if req.opts.body}<p class="text-body text-fg-2">{req.opts.body}</p>{/if}
			{#if req.opts.items && req.opts.items.length > 0}
				<ul class="list-disc space-y-1 pl-5 text-body text-fg-2">
					{#each req.opts.items as item, i (i)}<li>{item}</li>{/each}
				</ul>
			{/if}
			<div class="mt-2 flex justify-end gap-2">
				<Button variant="ghost" onclick={() => answer(false)}>{req.opts.cancelLabel ?? strings.overlays.cancel}</Button>
				<Button type="submit" variant={req.opts.danger ? 'danger' : 'primary'}>
					{req.opts.confirmLabel ?? strings.overlays.confirm}
				</Button>
			</div>
		</form>
	{/if}
</dialog>
