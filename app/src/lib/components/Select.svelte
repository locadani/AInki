<script lang="ts">
	import Icon from './Icon.svelte';

	let {
		label,
		value = $bindable(''),
		options,
		hideLabel = false
	}: {
		label: string;
		value?: string;
		options: { value: string; label: string }[];
		hideLabel?: boolean;
	} = $props();
</script>

<label>
	{#if !hideLabel}<span>{label}</span>{/if}
	<span class="box">
	<select
		class="control"
		aria-label={label}
		{value}
		onchange={(event) => (value = event.currentTarget.value)}
	>
		{#each options as option (option.value)}
			<option value={option.value}>{option.label}</option>
		{/each}
	</select>
	<Icon name="chevron-down" size={20} />
	</span>
</label>

<style>
	label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: 15px;
		font-weight: 700;
	}

	.box {
		position: relative;
		display: block;
	}

	/* The arrow is drawn here, so it can sit as far from the edge as the text does. */
	select.control {
		appearance: none;
		padding-right: 44px;
		font-size: 16px;
	}

	.box :global(svg) {
		position: absolute;
		top: 50%;
		right: 12px;
		translate: 0 -50%;
		pointer-events: none;
	}
</style>
