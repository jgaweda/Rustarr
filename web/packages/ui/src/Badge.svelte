<!--
	A small pill: a count or a short label. Status tones mean status only.
-->
<script lang="ts" module>
	export type BadgeTone = 'neutral' | 'info' | 'ok' | 'warn' | 'error' | 'accent';
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';

	interface Props {
		tone?: BadgeTone;
		class?: string;
		children?: Snippet;
	}

	let { tone = 'neutral', class: klass = '', children }: Props = $props();

	const tones: Record<BadgeTone, string> = {
		neutral: 'bg-surface-3 text-fg-2',
		info: 'bg-info/15 text-info',
		ok: 'bg-ok/15 text-ok',
		warn: 'bg-warn/15 text-warn',
		error: 'bg-error/15 text-error',
		accent: 'bg-accent-soft text-accent'
	};
</script>

<span
	class="inline-flex h-5 min-w-5 items-center justify-center rounded-full px-2 text-caption tabular-nums transition-colors duration-(--duration-fast) {tones[tone]} {klass}"
>
	{@render children?.()}
</span>
