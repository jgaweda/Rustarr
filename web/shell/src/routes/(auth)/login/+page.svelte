<script lang="ts">
	import { errorInfo } from '@platform/web-sdk';
	import { Button } from '@platform/ui';
	import { api } from '$lib/api/client';
	import { loadManifest } from '$lib/shell/manifest.svelte';
	import { strings } from '$lib/shell/strings';

	let username = $state('');
	let password = $state('');
	let busy = $state(false);
	let message: string | null = $state(null);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim() || !password) {
			message = strings.auth.required;
			return;
		}
		busy = true;
		message = null;
		try {
			await api('/auth/login', { method: 'POST', json: { username: username.trim(), password }, noRedirect: true });
			// The root layout's guard moves on to `next` once the manifest has a user.
			await loadManifest();
		} catch (err) {
			message = errorInfo(err).message;
			password = '';
		} finally {
			busy = false;
		}
	}
</script>

<h1 class="text-title-3 text-fg-1">{strings.auth.signInTitle}</h1>
<p class="mt-1 text-body text-fg-2">{strings.auth.signInBody}</p>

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
			autocomplete="current-password"
			required
			class="h-10 rounded-(--radius-s) border border-line-2 bg-surface-0 px-3 text-body text-fg-1"
		/>
	</label>
	{#if message}
		<p role="alert" class="text-footnote text-error">{message}</p>
	{/if}
	<Button type="submit" variant="primary" {busy}>{busy ? strings.auth.signingIn : strings.auth.signIn}</Button>
</form>
