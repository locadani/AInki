<!-- Adding cards to a deck: what to make them from, then the check of them. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields, Proposal } from '#lib/cards.ts';
	import AiPopup, { hasPopup } from '#lib/components/AiPopup.svelte';
	import Button from '#lib/components/Button.svelte';
	import CardFields from '#lib/components/CardFields.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import RegenerateDialog from '#lib/components/RegenerateDialog.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { draft } from '#lib/draft.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { hasSession, session } from '#lib/session.svelte.ts';

	/** What the AI made the cards from. */
	interface Source {
		word: string;
		sentence: string;
		understood: string;
		fromSentence: boolean;
		/** Whether a new version took its place, with perhaps another example. */
		replaced: boolean;
	}

	/** The cards on the check screen. Without them, this is the input screen. */
	interface Cards {
		/** Chosen here, so that the same save sent twice makes one note. */
		id: string;
		fields: Fields;
		editing: boolean;
		/** `null` for cards written by hand. */
		source: Source | null;
		failure: string;
		/** Whether a save got no answer, so the server may have the note. */
		unsure: boolean;
	}

	/** What of this screen outlives a reload or an ended session. */
	interface Kept {
		word: string;
		sentence: string;
		hints: string;
		cards: Pick<Cards, 'id' | 'fields' | 'editing' | 'source'> | null;
	}

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const back = () => goto('/');
	const key = `${session.me!.id}:add:${id}`;
	const kept = draft.load<Kept>(key);

	let deck = $state<Deck & { learning: string }>();
	let failed = $state(false);
	let word = $state(kept?.word ?? '');
	let sentence = $state(kept?.sentence ?? '');
	let hints = $state(kept?.hints ?? '');
	// A save may have been on its way when the page went: send the fields again.
	let cards = $state<Cards | null>(
		kept?.cards ? { ...kept.cards, failure: '', unsure: true } : null
	);
	/** Why "Make cards" did not: a line of text, or a popup. */
	let failure = $state('');
	let problem = $state<ApiError | null>(null);
	let making = $state(false);
	let regenerating = $state(false);
	/** Whether the last thing done here was saving cards. */
	let saved = $state(false);
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);

	$effect(() => {
		draft.save(key, {
			word,
			sentence,
			hints,
			cards: cards && {
				id: cards.id,
				fields: cards.fields,
				editing: cards.editing,
				source: cards.source
			}
		} satisfies Kept);
	});
	// Left on purpose: with no session, the screen was taken away instead.
	onDestroy(() => {
		if (hasSession()) draft.clear(key);
	});

	onMount(async () => {
		try {
			deck = await api<Deck & { learning: string }>('GET', url);
		} catch {
			failed = true;
		}
	});

	function check(fields: Fields, source: Source | null) {
		cards = {
			id: crypto.randomUUID(),
			fields,
			// Written by hand, there is nothing to read yet.
			editing: !source,
			source,
			failure: '',
			unsure: false
		};
	}

	function writeByHand() {
		saved = false;
		failure = '';
		check({ word: '', translation: '', explanation: '' }, null);
	}

	const make = once(async () => {
		const given = { word: word.trim(), sentence: sentence.trim() };
		saved = false;
		failure = '';
		making = true;
		try {
			const proposal = await api<Proposal>('POST', `${url}/ai/card`, given);
			const { translation, explanation, understood_word, from_sentence } = proposal;
			check(
				{ word: proposal.word, translation, explanation },
				{
					...given,
					understood: understood_word,
					fromSentence: from_sentence,
					replaced: false
				}
			);
		} catch (caught) {
			if (hasPopup(caught)) problem = caught;
			else failure = caught instanceof ApiError ? caught.code : 'failed';
		} finally {
			making = false;
		}
	});

	/** The line saying what the AI took from what was typed. */
	function understood(source: Source): string {
		// The learning language decides which letters are capitals of which.
		const plain = (text: string) => text.normalize().toLocaleLowerCase(deck?.learning);
		const fixed = source.understood !== '' && plain(source.understood) !== plain(source.word);
		const key = fixed
			? source.fromSentence
				? 'understood_fixed_sentence'
				: 'understood_fixed'
			: source.fromSentence
				? 'understood_checked'
				: 'understood_new';
		return t(key, { word: source.understood || source.word });
	}

	const save = once(async () => {
		const sending = cards;
		if (!sending) return;
		sending.failure = '';
		saving = true;
		const fields = { ...sending.fields };
		try {
			await api('POST', `${url}/notes`, { id: sending.id, ...fields });
			// A note the server already had is left as it was: send what changed since.
			if (sending.unsure) await api('PUT', `/api/notes/${sending.id}`, fields);
		} catch (caught) {
			const code = caught instanceof ApiError ? caught.code : 'failed';
			sending.unsure ||= code === 'failed';
			sending.failure = code;
			return;
		} finally {
			saving = false;
		}
		cards = null;
		word = sentence = '';
		saved = true;
	});

	/** The sentence about the two cards, cut where the directions go. */
	const makes = $derived(t('makes_cards').split(/(\{\w+\})/));
</script>

{#if failed}
	<Failed />
{:else if deck && !cards}
	<ScreenHeader
		title={t('add_to', { name: deck.name })}
		backLabel={t('back_to_decks')}
		onback={back}
	/>
	{#if saved}
		<div class="saved"><Notice text={t('cards_saved', { name: deck.name })} /></div>
	{/if}
	<div class="input">
		<div>
			<p class="heading">{t('add_heading')}</p>
			<p class="explanation">{t('add_explanation')}</p>
		</div>
		<Field
			label={t('word')}
			placeholder={t('word_placeholder')}
			maxlength={100}
			autocomplete="off"
			readonly={making}
			bind:value={word}
		/>
		<Field
			label={t('sentence')}
			placeholder={t('sentence_placeholder')}
			maxlength={500}
			autocomplete="off"
			readonly={making}
			bind:value={sentence}
		/>
		{#if word.trim()}
			<div class="make">
				{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
				<Button label={t('make_cards')} disabled={making} onpress={make} />
			</div>
		{/if}
	</div>
	<div class="rest"></div>
	<div class="by-hand">
		<Button
			label={t('write_yourself')}
			kind="underlined"
			disabled={making}
			onpress={writeByHand}
		/>
	</div>
{:else if deck && cards}
	<ScreenHeader
		title={t('cards_for', { name: deck.name })}
		backLabel={t('discard_back')}
		onback={back}
	/>
	<div class="check">
		{#if cards.source}
			<div class="source">
				<span>
					{t(cards.source.sentence ? 'typed_both' : 'typed_word', {
						word: cards.source.word,
						sentence: cards.source.sentence
					})}
				</span>
				{#if !cards.source.replaced}<b>{understood(cards.source)}</b>{/if}
			</div>
		{/if}
		<div class="card">
			<CardFields bind:fields={cards.fields} editing={cards.editing} readonly={saving} />
		</div>
		<div class="makes">
			{#each makes as part}
				{#if part === '{forward}'}<b>{t('word_to_translation')}</b>
				{:else if part === '{backward}'}<b>{t('translation_to_word')}</b>
				{:else}{part}{/if}
			{/each}
		</div>
	</div>
	<div class="bottom">
		<div class="pair">
			<div>
				<Button
					label={cards.editing ? t('done_editing') : t('edit')}
					kind="secondary"
					onpress={() => cards && (cards.editing = !cards.editing)}
				/>
			</div>
			{#if cards.source}
				<div>
					<Button
						label={t('regenerate')}
						kind="secondary"
						disabled={saving}
						onpress={() => (regenerating = true)}
					/>
				</div>
			{/if}
		</div>
		{#if cards.failure}<Notice kind="error" text={errorText(cards.failure)} />{/if}
		<Button label={t('save_cards')} disabled={saving} onpress={save} />
	</div>
	{#if regenerating}
		<RegenerateDialog
			deckId={id}
			current={cards.fields}
			bind:hints
			onaccept={(fields) => {
				if (!cards?.source) return;
				cards.fields = fields;
				cards.source.replaced = true;
			}}
			onclose={() => (regenerating = false)}
		/>
	{/if}
{/if}

{#if problem}
	<AiPopup {problem} onclose={() => (problem = null)} />
{/if}

<style>
	.saved {
		margin: 0 16px 12px;
	}

	.input {
		display: flex;
		flex-direction: column;
		gap: 18px;
		padding: 12px 16px;
	}

	.heading {
		margin: 0 0 6px;
		font-size: 22px;
		font-weight: 700;
		line-height: 1.35;
	}

	.explanation {
		margin: 0;
		color: var(--muted);
		font-size: 15px;
		line-height: 1.5;
	}

	.make {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.rest {
		flex: 1;
	}

	.by-hand {
		padding: 16px 16px 24px;
	}

	.check {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 0 16px;
	}

	.source {
		overflow-wrap: anywhere;
		color: var(--muted);
		font-size: 14px;
		line-height: 1.4;
	}

	.source b {
		display: block;
		color: var(--ink);
	}

	.card {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 14px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
	}

	.makes {
		padding: 0 4px;
		color: var(--muted);
		font-size: 15px;
		line-height: 1.5;
	}

	.makes b {
		color: var(--ink);
	}

	.pair {
		display: flex;
		gap: 10px;
	}

	.pair > div {
		flex: 1;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
	}
</style>
