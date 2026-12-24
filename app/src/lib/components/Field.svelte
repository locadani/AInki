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
		/** One line of text that wraps, in a box that grows as tall as it needs. */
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

	// A box that grows wraps its text, but still takes no line breaks.
	function wrapped(event: Event & { currentTarget: HTMLTextAreaElement }) {
		const text = event.currentTarget.value.replace(/[\r\n]+/g, ' ');
		if (text !== event.currentTarget.value) event.currentTarget.value = text;
		value = text;
	}

	function enter(event: KeyboardEvent) {
		if (event.key === 'Enter' && !event.isComposing) event.preventDefault();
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
	{:else if grows}
		<!-- An unseen copy of the text gives the box its height. -->
		<span class="grows" data-value={value}>
			<textarea
				class="control"
				aria-label={label}
				{value}
				rows="1"
				{maxlength}
				{placeholder}
				{autocomplete}
				{readonly}
				onkeydown={enter}
				oninput={wrapped}
			></textarea>
		</span>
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

	.grows {
		display: grid;
	}

	.grows > *,
	.grows::after {
		grid-area: 1 / 1;
		min-width: 0;
	}

	/* The box and the copy of its text are set alike: one line is 52px tall. */
	.grows > textarea.control,
	.grows::after {
		box-sizing: border-box;
		min-height: 52px;
		padding: 11.75px 12px;
		font-size: 17px;
		font-weight: 400;
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: break-word;
	}

	.grows > textarea.control {
		height: 100%;
		resize: none;
		overflow: hidden;
	}

	.grows::after {
		content: attr(data-value) ' ';
		visibility: hidden;
		border: 1.5px solid transparent;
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
