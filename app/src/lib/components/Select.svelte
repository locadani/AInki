<script lang="ts">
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
</label>

<style>
	label {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: 15px;
		font-weight: 700;
	}

	select.control {
		font-size: 16px;
	}
</style>
