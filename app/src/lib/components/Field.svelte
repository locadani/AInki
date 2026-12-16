<script lang="ts">
	import type { FullAutoFill } from 'svelte/elements';
	import { t } from '#lib/i18n/index.ts';
	import Icon from './Icon.svelte';

	let {
		label,
		value = $bindable(''),
		hideLabel = false,
		type = 'text',
		placeholder,
		hint,
		maxlength,
		autocomplete,
		rows = 3,
		max,
		readonly = false,
		tip,
		open = false,
		ontip
	}: {
		label: string;
		value?: string;
		hideLabel?: boolean;
		/** An input type, or `textarea`. `numeric` and `decimal` pick the keyboard. */
		type?: string;
		placeholder?: string;
		hint?: string;
		maxlength?: number;
		autocomplete?: FullAutoFill;
		rows?: number;
		/** The latest date of a `date` field. */
		max?: string;
		readonly?: boolean;
		/** With it, the label has an (i) button that explains the field. */
		tip?: string;
		/** Whether the explanation shows; the screen keeps at most one open. */
		open?: boolean;
		ontip?: () => void;
	} = $props();

	// A number input would refuse or change what is typed, so it stays text.
	const inputmode = $derived(type === 'numeric' || type === 'decimal' ? type : undefined);

	function typed(event: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }) {
		value = event.currentTarget.value;
	}
</script>

<label>
	{#if !hideLabel}
		<span class="name">
			{label}
			{#if tip && ontip}
				<button type="button" aria-label={t('what_is', { name: label })} onclick={() => ontip()}>
					<Icon name="info" size={18} />
				</button>
			{/if}
		</span>
		{#if tip && open}<div class="tip" role="tooltip">{tip}</div>{/if}
	{/if}
	{#if type === 'textarea'}
		<textarea
			class="control"
			aria-label={label}
			{value}
			{rows}
			{maxlength}
			{placeholder}
			{autocomplete}
			{readonly}
			oninput={typed}
		></textarea>
	{:else}
		<input
			class="control"
			aria-label={label}
			type={inputmode ? 'text' : type}
			{inputmode}
			{value}
			{maxlength}
			{placeholder}
			{autocomplete}
			{max}
			{readonly}
			oninput={typed}
		/>
	{/if}
	{#if hint}<small>{hint}</small>{/if}
</label>

<style>
	label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: 15px;
		font-weight: 700;
	}

	.name {
		display: flex;
		align-items: center;
	}

	.name button {
		flex: none;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		margin: -10px 0 -10px -6px;
		background: transparent;
		color: var(--muted);
	}

	.tip {
		padding: 10px 12px;
		border-radius: 10px;
		background: #fff;
		border: 1px solid var(--border);
		color: var(--muted);
		font-size: 14px;
		font-weight: 400;
		line-height: 1.4;
	}

	textarea.control {
		height: auto;
		padding: 10px 12px;
		line-height: 1.5;
	}

	small {
		color: var(--muted);
		font-size: 13px;
		font-weight: 400;
	}
</style>
