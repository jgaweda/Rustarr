<!--
	First run: create the admin account. Only reachable while `flags.needs_setup` is true (the
	root layout's guard sends everyone else away).
-->
<script lang="ts">
	import { errorInfo } from '@platform/web-sdk';
	import { Button } from '@platform/ui';
	import { api } from '$lib/api/client';
	import { loadManifest } from '$lib/shell/manifest.svelte';
	import { toast } from '$lib/shell/overlays.svelte';
	import { strings } from '$lib/shell/strings';

	let username = $state('');
	let password = $state('');
	let repeat = $state('');
	let busy = $state(false);
	let message: string | null = $state(null);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim() || !password) {
			message = strings.auth.required;
			return;
		}
		if (password !== repeat) {
			message = strings.auth.mismatch;
			return;
		}
		busy = true;
		message = null;
		try {
			await api('/auth/setup', { method: 'POST', json: { username: username.trim(), password }, noRedirect: true });
			toast({ message: strings.auth.setupDone, tone: 'success' });
			await loadManifest();
		} catch (err) {
			message = errorInfo(err).message;
		} finally {
			busy = false;
		}
	}
</script>

<h1 class="text-title-3 text-fg-1">{strings.auth.setupTitle}</h1>
<p class="mt-1 text-body text-fg-2">{strings.auth.setupBody}</p>

<form class="mt-6 flex flex-col gap-4" onsubmit={submit} novalidate>
	<label class="flex flex-col gap-1.5">
		<span class="text-footnote text-fg-2">{strings.auth.username}</span>
		<input
			bind:value={username}
			name="username"
			autocomplete="username"
			autocapitalize="none"
			spellcheck="false"
			required
			class="h-10 rounded-(--radius-s) border border-line-2 bg-surface-0 px-3 text-body text-fg-1"
		/>
	</label>
	<label class="flex flex-col gap-1.5">
		<span class="text-footnote text-fg-2">{strings.auth.password}</span>
		<input
			bind:value={password}
			name="password"
			type="password"
			autocomplete="new-password"
			required
			class="h-10 rounded-(--radius-s) border border-line-2 bg-surface-0 px-3 text-body text-fg-1"
		/>
	</label>
	<label class="flex flex-col gap-1.5">
		<span class="text-footnote text-fg-2">{strings.auth.confirmPassword}</span>
		<input
			bind:value={repeat}
			name="repeat"
			type="password"
			autocomplete="new-password"
			required
			class="h-10 rounded-(--radius-s) border border-line-2 bg-surface-0 px-3 text-body text-fg-1"
		/>
	</label>
	{#if message}
		<p role="alert" class="text-footnote text-error">{message}</p>
	{/if}
	<Button type="submit" variant="primary" {busy}>{busy ? strings.auth.creating : strings.auth.createAccount}</Button>
</form>
