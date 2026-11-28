<!--
	The "error" data state: title, message, help, the error code, a retry and "Copy details".
	Server errors keep the server's code and request id (ARCH 17.4).
-->
<script lang="ts">
	import { errorInfo } from '@platform/web-sdk';
	import Button from './Button.svelte';
	import { strings } from './strings';

	interface Props {
		error: unknown;
		/** Overrides the error's own title. */
		title?: string;
		onretry?: () => void;
		/** A smaller version for widgets and inline panels. */
		compact?: boolean;
		/** Extra fields copied with the details, for example the module and route. */
		context?: Record<string, unknown>;
		/** Heading level. Default 2. */
		level?: 1 | 2 | 3;
		class?: string;
	}

	let { error, title, onretry, compact = false, context = {}, level = 2, class: klass = '' }: Props =
		$props();

	const info = $derived(errorInfo(error));
	const heading = $derived(title ?? info.title ?? strings.errorTitle);

	let copyState: 'idle' | 'copied' | 'failed' = $state('idle');
	let copyTimer: ReturnType<typeof setTimeout> | undefined;

	function details(): string {
		return JSON.stringify(
			{
				code: info.code,
				message: info.message,
				title: info.title,
				status: info.status,
				request_id: info.requestId,
				chain: info.chain,
				url: typeof location === 'undefined' ? null : location.pathname + location.search,
				at: new Date().toISOString(),
				...context
			},
			null,
			2
		);
	}

	async function copy() {
		clearTimeout(copyTimer);
		try {
			await navigator.clipboard.writeText(details());
			copyState = 'copied';
		} catch {
			copyState = 'failed';
		}
		copyTimer = setTimeout(() => (copyState = 'idle'), 2000);
	}

	$effect(() => () => clearTimeout(copyTimer));
</script>

<div
	role="alert"
	class="flex flex-col {compact ? 'gap-1 p-3 text-left' : 'items-center gap-3 px-6 py-12 text-center'} {klass}"
>
	<svelte:element this={`h${level}`} class="{compact ? 'text-callout' : 'text-title-3'} text-fg-1">
		{heading}
	</svelte:element>
	<p class="max-w-prose {compact ? 'text-footnote' : 'text-body'} text-fg-2">{info.message}</p>
	{#if info.help && !compact}
		<p class="max-w-prose text-footnote text-fg-3">{info.help}</p>
	{/if}
	<p class="text-caption text-fg-3 tabular-nums">
		<span>{strings.code}: <code class="font-mono">{info.code}</code></span>
		{#if info.requestId}
			<span class="ml-2">{strings.requestId}: <code class="font-mono">{info.requestId}</code></span>
		{/if}
	</p>
	<div class="mt-1 flex flex-wrap items-center gap-2 {compact ? '' : 'justify-center'}">
		{#if onretry}
			<Button size={compact ? 's' : 'm'} variant="primary" onclick={onretry}>{strings.retry}</Button>
		{/if}
		<Button size={compact ? 's' : 'm'} variant="ghost" onclick={copy}>
			{copyState === 'copied' ? strings.copied : copyState === 'failed' ? strings.copyFailed : strings.copyDetails}
		</Button>
		<span class="sr-only" aria-live="polite">{copyState === 'copied' ? strings.copied : ''}</span>
	</div>
</div>
