<script lang="ts">
	import type { FullAutoFill } from 'svelte/elements';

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
		list,
		max,
		readonly = false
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
		/** The id of a `datalist` with suggestions. */
		list?: string;
		/** The latest date of a `date` field. */
		max?: string;
		readonly?: boolean;
	} = $props();

	// A number input would refuse or change what is typed, so it stays text.
	const inputmode = $derived(type === 'numeric' || type === 'decimal' ? type : undefined);

	function typed(event: Event & { currentTarget: HTMLInputElement | HTMLTextAreaElement }) {
		value = event.currentTarget.value;
	}
</script>

<label>
	{#if !hideLabel}<span>{label}</span>{/if}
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
			{list}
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
