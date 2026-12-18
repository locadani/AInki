<script module lang="ts">
	export type ButtonKind =
		| 'primary'
		| 'secondary'
		| 'danger'
		| 'dangerOutline'
		| 'link'
		| 'underlined'
		| 'row'
		| 'dangerRow'
		| 'menu'
		| 'dangerMenu';
</script>

<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';

	let {
		label,
		kind = 'primary',
		icon,
		labelled = false,
		disabled = false,
		onpress
	}: {
		label: string;
		kind?: ButtonKind;
		/** Shown instead of the label, which then only names the button. */
		icon?: IconName;
		/** With it, the icon shows before the label instead. */
		labelled?: boolean;
		disabled?: boolean;
		onpress: () => void;
	} = $props();
</script>

<button type="button" class={kind} {disabled} aria-label={label} onclick={() => onpress()}>
	{#if icon}<Icon name={icon} />{/if}
	{#if !icon || labelled}{label}{/if}
</button>

<style>
	button {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		width: 100%;
		min-height: 52px;
		padding: 0 14px;
		border-radius: 12px;
		font-size: 17px;
		font-weight: 700;
	}

	button:disabled {
		opacity: 0.4;
	}

	.primary {
		background: var(--accent);
		color: #fff;
	}

	.danger {
		background: var(--danger);
		color: #fff;
	}

	.secondary,
	.dangerOutline,
	.row,
	.dangerRow {
		background: #fff;
		border: 1.5px solid var(--border);
	}

	.link,
	.underlined {
		background: transparent;
		color: var(--accent);
	}

	.underlined {
		text-decoration: underline;
	}

	.menu,
	.dangerMenu {
		background: #fff;
	}

	.row,
	.dangerRow,
	.menu,
	.dangerMenu {
		justify-content: flex-start;
	}

	.dangerOutline,
	.dangerRow,
	.dangerMenu {
		color: var(--danger);
	}
</style>
