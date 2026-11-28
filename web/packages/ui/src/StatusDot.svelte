<!--
	A status dot. Colour cross-fades in 160ms. A change to error adds one 500ms ring, once.
	Always pair it with text, or set `label` so screen readers get the status.
-->
<script lang="ts" module>
	export type Status = 'ok' | 'degraded' | 'down' | 'unknown' | 'info';
</script>

<script lang="ts">
	import { strings } from './strings';

	interface Props {
		status: Status;
		/** Accessible text. Defaults to the status name. */
		label?: string;
		/** Hover text, for example the health message. */
		title?: string;
		class?: string;
	}

	let { status, label, title, class: klass = '' }: Props = $props();

	const colors: Record<Status, string> = {
		ok: 'bg-ok',
		degraded: 'bg-warn',
		down: 'bg-error',
		info: 'bg-info',
		unknown: 'bg-fg-3'
	};

	const text = $derived(label ?? (status === 'info' ? strings.status.unknown : strings.status[status]));

	let ring: HTMLSpanElement | null = $state(null);
	let previous: Status | null = null;

	$effect(() => {
		const now = status;
		const before = previous;
		previous = now;
		if (before === null || before === now || now !== 'down' || !ring) return;
		if (typeof ring.animate !== 'function') return;
		if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) return;
		ring.animate(
			[
				{ opacity: 0.6, transform: 'scale(1)' },
				{ opacity: 0, transform: 'scale(2.2)' }
			],
			{ duration: 500, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' }
		);
	});
</script>

<span class="relative inline-flex size-2 shrink-0 {klass}" {title}>
	<span
		bind:this={ring}
		aria-hidden="true"
		class="pointer-events-none absolute inset-0 rounded-full opacity-0 {colors[status]}"
	></span>
	<span
		aria-hidden="true"
		class="size-2 rounded-full transition-colors duration-(--duration-fast) {colors[status]}"
	></span>
	<span class="sr-only">{text}</span>
</span>
