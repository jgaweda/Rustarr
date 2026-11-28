<!--
	The top bar: the current space or page title, and the user menu. Search and notifications
	come with the command palette and the bell (task P1.8).
-->
<script lang="ts">
	import type { UserInfo } from '$lib/api/generated';
	import Icon from './Icon.svelte';
	import { strings } from './strings';

	interface Props {
		title: string;
		user: UserInfo | null;
		onsignout: () => void;
	}

	let { title, user, onsignout }: Props = $props();
</script>

<header
	class="vt-topbar flex min-h-(--toolbar-h) shrink-0 items-center justify-between gap-3 border-b border-line-1 bg-surface-0 px-(--gutter) pt-(--safe-area-top)"
>
	<p class="truncate text-title-3 text-fg-1" aria-live="polite">{title}</p>
	{#if user}
		<div class="flex items-center gap-2">
			<span class="hidden text-footnote text-fg-3 sm:inline" title={strings.nav.signedInAs(user.username)}>
				{user.username}
			</span>
			<button
				type="button"
				onclick={onsignout}
				class="flex size-10 items-center justify-center rounded-(--radius-m) text-fg-2 hover:bg-surface-2 hover:text-fg-1"
			>
				<Icon name="log-out" size={18} />
				<span class="sr-only">{strings.nav.signOut}</span>
			</button>
		</div>
	{/if}
</header>
