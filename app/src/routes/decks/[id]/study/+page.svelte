<!-- Studying a deck: a card, its answer, and how well it was known. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { interval } from '#lib/format.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { leaving } from '#lib/leave.ts';
	import { once } from '#lib/once.ts';
	import { doneText, type Study } from '#lib/study.ts';

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const next = () => api<Study>('GET', `${url}/study`);

	/** The buttons, in the order of the ratings 1 to 4 and of the previews. */
	const ratings = ['again', 'hard', 'good', 'easy'] as const;

	let deck = $state<Deck>();
	let study = $state<Study>();
	let answered = $state(false);
	/** When the answer appeared. */
	let answeredAt = 0;
	/** The rating buttons appear where "Show answer" was: a second tap on it is not a rating. */
	const SECOND_TAP_MS = 350;
	let failed = $state(false);
	/** Why the last rating did not lead to the next card. */
	let failure = $state('');

	const leave = leaving();

	onMount(async () => {
		try {
			[deck, study] = await Promise.all([api<Deck>('GET', url), next()]);
		} catch {
			failed = true;
		}
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	function show() {
		answered = true;
		answeredAt = performance.now();
	}

	// A second tap while the first is on its way does nothing.
	const rate = once(async (rating: number) => {
		const card = study?.card;
		if (!card || performance.now() - answeredAt < SECOND_TAP_MS) return;
		failure = '';
		try {
			try {
				const url = `/api/cards/${card.card_id}/review`;
				await api('POST', url, { rating, seen: card.seen });
			} catch (caught) {
				// Rated meanwhile, maybe by a tap whose answer got lost, or deleted:
				// go on. If it is the deck that is gone, getting the next card fails.
				if (!['stale', 'not_found'].includes(code(caught))) throw caught;
			}
			study = await next();
			answered = false;
		} catch (caught) {
			failure = code(caught);
		}
	});
</script>

{#if failed}
	<Failed />
{:else if deck && study}
	<ScreenHeader
		title={deck.name}
		backLabel={t('back_to_deck')}
		onback={() => leave(`/decks/${id}`)}
	/>
	{#if study.card}
		{@const card = study.card}
		<div class="card">
			{#each card.front as text}
				<div class="front">{text}</div>
			{/each}
			{#if answered}
				<hr />
				<!-- The first field is what was asked for; the rest explains it. -->
				<div class="answer">{card.back[0]}</div>
				{#each card.back.slice(1) as text}
					{#if text}<div class="explanation">{text}</div>{/if}
				{/each}
			{/if}
		</div>
		<div class="bottom">
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			{#if answered}
				<div class="ratings">
					{#each ratings as name, index}
						<button type="button" class={name} onclick={() => rate(index + 1)}>
							<b>{t(name)}</b>
							<span>{interval(card.previews[index], t)}</span>
						</button>
					{/each}
				</div>
			{:else}
				<Button label={t('show_answer')} onpress={show} />
			{/if}
		</div>
	{:else}
		<div class="done" role="status">
			<b>{t('done_today')}</b>
			<p>{doneText(deck.name, study.day_start_hour)}</p>
		</div>
	{/if}
{/if}

<style>
	.card {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 14px;
		margin: 0 16px;
		padding: 32px 20px;
		overflow-wrap: anywhere;
		border: 1px solid #dde2ea;
		border-radius: 20px;
		background: #fff;
		text-align: center;
	}

	.front,
	.answer {
		font-size: 36px;
		font-weight: 700;
		white-space: pre-line;
	}

	.answer {
		color: var(--accent);
	}

	hr {
		align-self: stretch;
		margin: 0;
		border: 0;
		border-top: 1px solid #dde2ea;
	}

	.explanation {
		align-self: stretch;
		font-size: 16px;
		line-height: 1.6;
		white-space: pre-line;
		text-align: left;
	}

	/* Stays in reach however long the card is. */
	.bottom {
		position: sticky;
		bottom: 0;
		background: var(--page);
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 16px 16px 24px;
	}

	.ratings {
		display: flex;
		gap: 8px;
	}

	.ratings button {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		min-width: 0;
		min-height: 60px;
		padding: 0 2px;
		border-radius: 12px;
		color: #fff;
	}

	.ratings b {
		font-size: 16px;
	}

	.ratings span {
		font-size: 13px;
	}

	.again {
		background: var(--danger);
	}

	.hard {
		background: #8a5200;
	}

	.good {
		background: var(--count-due);
	}

	.easy {
		background: var(--count-new);
	}

	.done {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		padding: 24px;
		text-align: center;
	}

	.done b {
		font-size: 22px;
	}

	.done p {
		margin: 0;
		color: var(--muted);
		font-size: 16px;
		line-height: 1.5;
	}
</style>
