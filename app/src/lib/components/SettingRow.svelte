<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Icon from './Icon.svelte';

	let {
		label,
		value = $bindable(''),
		tip,
		open,
		ontip
	}: {
		label: string;
		value?: string;
		tip: string;
		/** Whether the explanation shows; the screen keeps at most one open. */
		open: boolean;
		ontip: () => void;
	} = $props();
</script>

<div class="row">
	<span>
		{label}
		<button type="button" aria-label={t('what_is', { name: label })} onclick={() => ontip()}>
			<Icon name="info" size={18} />
		</button>
	</span>
	<input
		class="control"
		aria-label={label}
		inputmode="numeric"
		{value}
		oninput={(event) => (value = event.currentTarget.value)}
	/>
	{#if open}<div class="tip" role="tooltip">{tip}</div>{/if}
</div>

<style>
	.row {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		min-height: 48px;
		font-size: 15px;
		font-weight: 700;
	}

	span {
		display: flex;
		align-items: center;
		min-width: 0;
	}

	/* Above the screen's "tap elsewhere to close" layer. */
	button {
		position: relative;
		z-index: 2;
		flex: none;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		margin-left: -6px;
		background: transparent;
		color: var(--muted);
	}

	input.control {
		flex: none;
		width: 110px;
		height: 44px;
		font-size: 16px;
	}

	.tip {
		position: absolute;
		top: 100%;
		right: 0;
		left: 0;
		z-index: 3;
		padding: 10px 12px;
		border-radius: 10px;
		background: var(--ink);
		color: #fff;
		font-size: 13px;
		font-weight: 400;
		line-height: 1.45;
	}
</style>
