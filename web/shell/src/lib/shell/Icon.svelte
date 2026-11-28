<script lang="ts">
	import { iconFor } from './icons';

	interface Props {
		name: string;
		size?: number;
		class?: string;
	}

	let { name, size = 20, class: klass = '' }: Props = $props();

	const Glyph = $derived(iconFor(name));
</script>

<Glyph {size} class={klass} aria-hidden="true" strokeWidth={1.75} />
