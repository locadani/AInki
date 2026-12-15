<!-- Every popup. It covers the screen, so a screen only decides whether it shows. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Button from './Button.svelte';
	import Notice from './Notice.svelte';

	let {
		title,
		text,
		headline,
		sub,
		rows = [],
		error,
		cancelLabel,
		oncancel,
		confirmLabel,
		onconfirm,
		danger = false,
		children
	}: {
		title: string;
		text?: string;
		headline?: string;
		sub?: string;
		rows?: { label: string; value: string }[];
		error?: string;
		/** A button shows only when it has a label. */
		cancelLabel?: string;
		oncancel?: () => void;
		confirmLabel?: string;
		onconfirm?: () => void;
		danger?: boolean;
		/** Fields, between the text and the buttons. */
		children?: Snippet;
	} = $props();
</script>

<div class="backdrop">
	<div class="box" role="dialog" aria-modal="true" aria-label={title}>
		<h2>{title}</h2>
		{#if headline}
			<div>
				<b class="headline">{headline}</b>
				{#if sub}<div class="sub">{sub}</div>{/if}
			</div>
		{/if}
		{#each rows as row}
			<div class="row"><span>{row.label}</span><b>{row.value}</b></div>
		{/each}
		{#if text}<p>{text}</p>{/if}
		{@render children?.()}
		{#if error}<Notice kind="error" text={error} />{/if}
		<div class="buttons">
			{#if cancelLabel}
				<div><Button label={cancelLabel} kind="secondary" onpress={() => oncancel?.()} /></div>
			{/if}
			{#if confirmLabel}
				<div>
					<Button
						label={confirmLabel}
						kind={danger ? 'danger' : 'primary'}
						onpress={() => onconfirm?.()}
					/>
				</div>
			{/if}
		</div>
	</div>
</div>

<style>
	.backdrop {
		position: fixed;
		inset: 0;
		z-index: 4;
		display: flex;
		overflow: auto;
		padding: 20px;
		background: #14213d99;
	}

	/* Centred by its margin, so a tall box can still be scrolled to its top. */
	.box {
		box-sizing: border-box;
		display: flex;
		flex-direction: column;
		gap: 14px;
		width: 100%;
		max-width: 440px;
		margin: auto;
		padding: 20px;
		overflow-wrap: anywhere;
		border-radius: 18px;
		background: #fff;
	}

	h2 {
		margin: 0;
		font-size: 20px;
	}

	.headline {
		font-size: 22px;
	}

	.sub {
		color: var(--muted);
	}

	.row {
		display: flex;
		justify-content: space-between;
		gap: 12px;
		font-size: 15px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
		white-space: pre-line;
	}

	.buttons {
		display: flex;
		gap: 8px;
	}

	.buttons > div {
		flex: 1;
	}
</style>
