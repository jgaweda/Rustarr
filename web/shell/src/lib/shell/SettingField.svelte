<!--
	One field of the generic settings form, generated from a SettingSpec (ARCH 3.6). Saves on
	commit (change event) with PUT /api/settings/{module}/{key} { value }.
-->
<script lang="ts">
	import { errorInfo } from '@platform/web-sdk';
	import { formatDuration } from '@platform/ui/format';
	import { api } from '$lib/api/client';
	import type { JsonValue, SettingSpec } from '$lib/api/generated';
	import { strings } from './strings';

	interface Props {
		module: string;
		spec: SettingSpec;
		value: JsonValue | undefined;
		canEdit: boolean;
	}

	let { module, spec, value, canEdit }: Props = $props();

	const id = $derived(`setting-${module}-${spec.key}`);
	const helpId = $derived(`${id}-help`);
	const disabled = $derived(!canEdit);

	// The field's own copy, seeded from the server value (or the default).
	let current: JsonValue = $state(null);
	$effect.pre(() => {
		current = value === undefined ? spec.default : value;
	});

	let saveState: 'idle' | 'saving' | 'saved' | 'error' = $state('idle');
	let message: string | null = $state(null);
	let savedTimer: ReturnType<typeof setTimeout> | undefined;

	async function save(next: JsonValue) {
		const before = current;
		current = next;
		saveState = 'saving';
		message = null;
		clearTimeout(savedTimer);
		try {
			await api(`/settings/${encodeURIComponent(module)}/${encodeURIComponent(spec.key)}`, {
				method: 'PUT',
				json: { value: next }
			});
			saveState = 'saved';
			savedTimer = setTimeout(() => (saveState = 'idle'), 2000);
		} catch (e) {
			current = before;
			saveState = 'error';
			message = errorInfo(e).message;
		}
	}

	function numberFrom(input: HTMLInputElement): number | null {
		if (input.value.trim() === '') return null;
		const n = Number(input.value);
		return Number.isFinite(n) ? Math.round(n) : null;
	}

	function onNumber(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const n = numberFrom(input);
		if (n === null || !input.checkValidity()) {
			saveState = 'error';
			message = input.validationMessage || null;
			return;
		}
		void save(n);
	}

	$effect(() => () => clearTimeout(savedTimer));

	const inputClass =
		'h-10 w-full rounded-(--radius-s) border border-line-2 bg-surface-0 px-3 text-body text-fg-1 disabled:opacity-60 sm:max-w-xs';
</script>

<div class="flex flex-col gap-1.5 py-3">
	{#if spec.kind.type === 'bool'}
		<label class="flex items-center gap-3" for={id}>
			<input
				{id}
				type="checkbox"
				class="size-5 accent-(--accent)"
				checked={current === true}
				{disabled}
				aria-describedby={spec.help ? helpId : undefined}
				onchange={(e) => void save((e.currentTarget as HTMLInputElement).checked)}
			/>
			<span class="text-body text-fg-1">{spec.label}</span>
		</label>
	{:else}
		<label for={id} class="text-body text-fg-1">{spec.label}</label>
		{#if spec.kind.type === 'int'}
			<input
				{id}
				type="number"
				inputmode="numeric"
				class={inputClass}
				min={spec.kind.min}
				max={spec.kind.max}
				step="1"
				value={typeof current === 'number' ? current : ''}
				{disabled}
				aria-describedby={spec.help ? helpId : undefined}
				onchange={onNumber}
			/>
		{:else if spec.kind.type === 'duration'}
			<div class="flex items-center gap-2">
				<input
					{id}
					type="number"
					inputmode="numeric"
					class={inputClass}
					min="0"
					step="1"
					value={typeof current === 'number' ? current : ''}
					{disabled}
					aria-describedby={spec.help ? helpId : undefined}
					onchange={onNumber}
				/>
				<span class="text-footnote text-fg-3">{strings.settings.ms}</span>
				{#if typeof current === 'number'}
					<span class="text-footnote text-fg-3 tabular-nums">({formatDuration(current)})</span>
				{/if}
			</div>
		{:else if spec.kind.type === 'select'}
			<select
				{id}
				class={inputClass}
				value={typeof current === 'string' ? current : ''}
				{disabled}
				aria-describedby={spec.help ? helpId : undefined}
				onchange={(e) => void save((e.currentTarget as HTMLSelectElement).value)}
			>
				{#each spec.kind.options as o (o.value)}
					<option value={o.value}>{o.label}</option>
				{/each}
			</select>
		{:else}
			<input
				{id}
				type="text"
				class="{inputClass} {spec.kind.type === 'path' ? 'font-mono' : ''}"
				value={typeof current === 'string' ? current : ''}
				spellcheck={spec.kind.type === 'path' ? 'false' : undefined}
				{disabled}
				aria-describedby={spec.help ? helpId : undefined}
				onchange={(e) => void save((e.currentTarget as HTMLInputElement).value)}
			/>
		{/if}
	{/if}

	{#if spec.help}
		<p id={helpId} class="text-footnote text-fg-3">{spec.help}</p>
	{/if}
	{#if spec.admin_only && !canEdit}
		<p class="text-footnote text-fg-3">{strings.settings.adminOnly}</p>
	{/if}
	<p class="min-h-4 text-footnote" aria-live="polite">
		{#if saveState === 'saving'}<span class="text-fg-3">{strings.settings.saving}</span>
		{:else if saveState === 'saved'}<span class="text-ok">{strings.settings.saved}</span>
		{:else if saveState === 'error' && message}<span class="text-error">{message}</span>{/if}
	</p>
</div>
