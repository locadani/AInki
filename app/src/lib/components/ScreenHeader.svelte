<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Icon from './Icon.svelte';

	let {
		title,
		backLabel,
		onback,
		onmenu
	}: {
		title: string;
		backLabel: string;
		onback: () => void;
		/** With it, the header has the "..." button of a deck. */
		onmenu?: () => void;
	} = $props();
</script>

<header>
	<button type="button" class="back" aria-label={backLabel} onclick={() => onback()}>
		<Icon name="chevron-left" />
	</button>
	<h1>{title}</h1>
	{#if onmenu}
		<button type="button" class="menu" aria-label={t('deck_options')} onclick={() => onmenu()}>
			<Icon name="ellipsis" />
		</button>
	{/if}
</header>

<style>
	header {
		display: flex;
		align-items: center;
		gap: 8px;
		padding: 12px 12px 8px;
	}

	h1 {
		min-width: 0;
		margin: 0;
		overflow-wrap: anywhere;
		font-size: 20px;
	}

	button {
		flex: none;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		border-radius: 12px;
		background: transparent;
	}

	.back :global(svg) {
		stroke-width: 2.2;
	}

	.menu {
		margin-left: auto;
	}
</style>
