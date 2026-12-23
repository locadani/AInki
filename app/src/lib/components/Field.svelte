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
		grows = false,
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
		/** The box is as wide as its placeholder, or its text if that is longer, up
		 * to the whole line. Only for a box of one line. */
		grows?: boolean;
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
		<!-- The two copies of the text, unseen, give a box that grows its width. -->
		<span
			class:grows
			class:whole={!grows}
			data-placeholder={grows ? placeholder : undefined}
			data-value={grows ? value : undefined}
		>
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
				size={grows ? 1 : undefined}
				oninput={typed}
			/>
		</span>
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

	.whole {
		display: contents;
	}

	.grows {
		display: inline-grid;
		grid-template-columns: minmax(0, max-content);
		align-self: flex-start;
		max-width: 100%;
	}

	.grows > * {
		grid-area: 1 / 1;
	}

	/* As the text in the box is set, with room for the caret. */
	.grows::before,
	.grows::after {
		grid-area: 1 / 1;
		visibility: hidden;
		box-sizing: border-box;
		height: 0;
		overflow: hidden;
		padding: 0 14px 0 12px;
		border: 1.5px solid transparent;
		font-size: 17px;
		font-weight: 400;
		white-space: pre;
	}

	.grows::before {
		content: attr(data-placeholder);
	}

	.grows::after {
		content: attr(data-value);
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
