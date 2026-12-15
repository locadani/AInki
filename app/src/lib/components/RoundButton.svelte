<!-- The yellow round button of the voice: a microphone, or the stop of a recording. -->
<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';

	let {
		label,
		icon,
		large = false,
		disabled = false,
		onpress
	}: {
		/** Names the button, which shows only its icon. */
		label: string;
		icon: IconName;
		/** The stop button of a recording, with a halo. */
		large?: boolean;
		disabled?: boolean;
		onpress: () => void;
	} = $props();
</script>

<button
	type="button"
	class:large
	{disabled}
	aria-label={label}
	onclick={() => onpress()}
>
	<Icon name={icon} size={large ? 36 : 26} />
</button>

<style>
	button {
		display: flex;
		flex: none;
		align-items: center;
		justify-content: center;
		width: 52px;
		height: 52px;
		border-radius: 999px;
		background: var(--make);
		color: var(--ink);
	}

	button:disabled {
		opacity: 0.4;
	}

	.large {
		width: 96px;
		height: 96px;
		box-shadow: 0 0 0 14px #ffc24740;
	}
</style>
