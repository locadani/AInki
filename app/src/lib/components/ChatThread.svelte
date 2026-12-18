<!--
	The messages of the chat about a card, newest at the bottom: what was asked on
	the right, and on the left the card it gave, small.
-->
<script lang="ts">
	import type { Step } from '#lib/chat.ts';
	import { t } from '#lib/i18n/index.ts';
	import Notice from './Notice.svelte';

	let {
		steps,
		pending,
		onlook
	}: {
		steps: Step[];
		/** The message on its way, or empty. */
		pending: string;
		/** An earlier card was tapped. */
		onlook: (index: number) => void;
	} = $props();

	/** When the toast was last asked for, or 0 while there is none. */
	let toast = $state(0);

	$effect(() => {
		if (!toast) return;
		const timer = setTimeout(() => (toast = 0), 1000);
		return () => clearTimeout(timer);
	});

	function tap(index: number) {
		if (index < steps.length - 1) onlook(index);
		else toast = performance.now() + 1;
	}
</script>

<!-- Any tap closes the toast; one on the current card then brings it again. -->
<svelte:window onclickcapture={() => (toast = 0)} />

<!-- Upside down, so that it stays at the newest without any scrolling by code. -->
<div class="scroll">
	<div class="thread">
		{#each steps as step, index}
			{#if step.asked}<div class="asked">{step.asked}</div>{/if}
			{#if step.edited}<div class="edited">{t('card_edit')}</div>{/if}
			<button type="button" class="card" onclick={() => tap(index)}>
				<b>{step.card.word} · {step.card.translation}</b>
				<span>{step.card.explanation}</span>
			</button>
		{/each}
		{#if pending}
			<div class="asked">{pending}</div>
			<div class="card waiting" role="status">{t('changing_card')}</div>
		{:else if steps.length === 1}
			<p>{t('chat_hint')}</p>
		{/if}
	</div>
</div>

{#if toast}
	<div class="toast"><div><Notice kind="toast" text={t('current_card')} /></div></div>
{/if}

<style>
	.scroll {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column-reverse;
		overflow: auto;
		padding: 8px 16px;
	}

	.thread {
		display: flex;
		flex-direction: column;
		gap: 8px;
		overflow-wrap: anywhere;
	}

	.asked,
	.edited,
	.card {
		border-radius: 16px;
		font-size: 15px;
		line-height: 1.4;
	}

	.asked,
	.edited {
		align-self: flex-end;
		max-width: 85%;
		padding: 10px 14px;
	}

	.asked {
		background: var(--accent);
		color: #fff;
		white-space: pre-line;
	}

	/* A change by hand is the learner's too, but nothing was said. */
	.edited {
		border: 1.5px solid var(--accent);
		background: #fff;
		color: var(--accent);
		font-weight: 700;
	}

	.card {
		align-self: flex-start;
		flex: none;
		display: flex;
		flex-direction: column;
		gap: 2px;
		width: 230px;
		box-sizing: border-box;
		padding: 8px 12px;
		border: 1px solid #dde2ea;
		background: #fff;
		text-align: left;
	}

	.card b {
		font-size: 14px;
	}

	.card span {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 3;
		line-clamp: 3;
		overflow: hidden;
		color: var(--muted);
		font-size: 11px;
		white-space: pre-line;
	}

	.waiting,
	p {
		color: var(--muted);
	}

	p {
		margin: 0;
		font-size: 14px;
		text-align: center;
	}

	/* Over the end of the thread, without moving it. */
	.toast {
		position: relative;
		height: 0;
		z-index: 3;
	}

	.toast > div {
		position: absolute;
		bottom: 10px;
		left: 50%;
		transform: translateX(-50%);
		white-space: nowrap;
	}
</style>
