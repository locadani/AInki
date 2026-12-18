<!-- Adding cards to a deck: what to make them from, then the check of them. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields, Proposal } from '#lib/cards.ts';
	import { openChat, sameFields, type Chat } from '#lib/chat.ts';
	import AiPopup, { hasPopup } from '#lib/components/AiPopup.svelte';
	import Button from '#lib/components/Button.svelte';
	import CardBox from '#lib/components/CardBox.svelte';
	import CardChat from '#lib/components/CardChat.svelte';
	import CardFields from '#lib/components/CardFields.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import RoundButton from '#lib/components/RoundButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { draft } from '#lib/draft.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { VOICE } from '#lib/features.ts';
	import { record, type Recording } from '#lib/recorder.ts';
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
		/** The chat that changed them, if there was one. */
		chat?: Chat | null;
		failure: string;
		/** Whether a save got no answer, so the server may have the note. */
		unsure: boolean;
	}

	/** What of this screen outlives a reload or an ended session. */
	interface Kept {
		word: string;
		sentence: string;
		cards: Pick<Cards, 'id' | 'fields' | 'editing' | 'source' | 'chat'> | null;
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
	// A save may have been on its way when the page went: send the fields again.
	let cards = $state<Cards | null>(
		kept?.cards ? { ...kept.cards, failure: '', unsure: true } : null
	);
	/** Why "Make cards" did not: a line of text, or a popup. */
	let failure = $state('');
	let problem = $state<ApiError | null>(null);
	let making = $state(false);
	/** The field being said, while the microphone is on. */
	let listening = $state<'word' | 'sentence' | null>(null);
	/** While the microphone starts, or a recording is on its way. */
	let hearing = $state(false);
	let recording: Recording | null = null;
	let left = false;
	/** Nothing is typed or tapped while one of these runs. */
	const busy = $derived(making || hearing);
	let chatting = $state(false);
	/** Whether the last thing done here was saving cards. */
	let saved = $state(false);
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);

	$effect(() => {
		draft.save(key, {
			word,
			sentence,
			cards: cards && {
				id: cards.id,
				fields: cards.fields,
				editing: cards.editing,
				source: cards.source,
				chat: cards.chat
			}
		} satisfies Kept);
	});
	// Left on purpose: with no session, the screen was taken away instead.
	onDestroy(() => {
		// Nothing is sent, and the microphone is let go.
		left = true;
		recording?.cancel();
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

	const LIMITS = { word: 100, sentence: 500 };

	/** Records, writes down what was said and puts it in the field `which`. */
	const listen = once(async (which: 'word' | 'sentence') => {
		saved = false;
		failure = '';
		hearing = true;
		try {
			const started = await record();
			// The screen went while the microphone was asked for.
			if (left) return started.cancel();
			recording = started;
			listening = which;
			const sound = await started.finished;
			recording = null;
			listening = null;
			// Cancelled: the screen was left.
			if (!sound) return;
			// Nothing was recorded: nothing is worth sending.
			if (sound.size === 0) throw new ApiError('nothing_heard');
			const form = new FormData();
			form.append('audio', sound);
			const { heard } = await api<{ heard: string }>('POST', `${url}/ai/voice`, form);
			// What is sent is what is seen, so the rest is cut off here.
			const text = [...heard].slice(0, LIMITS[which]).join('');
			if (which === 'word') word = text;
			else sentence = text;
		} catch (caught) {
			if (hasPopup(caught)) problem = caught;
			else failure = caught instanceof ApiError ? caught.code : 'failed';
		} finally {
			recording = null;
			listening = null;
			hearing = false;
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
	{#if making}
		<div class="waiting">
			<div class="spinner"><Icon name="loader-circle" size={56} /></div>
			<b role="status">{t('making_cards')}</b>
			<p>{t('making_cards_hint', { word: word.trim() })}</p>
		</div>
	{:else if listening}
		<div class="waiting">
			<RoundButton
				label={t('stop_recording')}
				icon="square"
				large
				onpress={() => recording?.stop()}
			/>
			<b role="status">{t('listening')}</b>
			<p>{t(listening === 'word' ? 'say_word_hint' : 'say_sentence_hint')}</p>
		</div>
	{:else}
		<div class="input">
			<div>
				<p class="heading">{t('add_heading')}</p>
				<p class="explanation">{t('add_explanation')}</p>
			</div>
			<div class="said">
				<span>{t('word')}</span>
				<div>
					<Field
						label={t('word')}
						hideLabel
						placeholder={t('word_placeholder')}
						maxlength={100}
						autocomplete="off"
						readonly={busy}
						bind:value={word}
					/>
					{#if VOICE && !word}
						<RoundButton
							label={t('say_word')}
							icon="mic"
							disabled={busy}
							onpress={() => listen('word')}
						/>
					{/if}
				</div>
			</div>
			<div class="said">
				<span>{t('sentence')}</span>
				<div>
					<Field
						label={t('sentence')}
						hideLabel
						placeholder={t('sentence_placeholder')}
						maxlength={500}
						autocomplete="off"
						readonly={busy}
						bind:value={sentence}
					/>
					{#if VOICE && !sentence}
						<RoundButton
							label={t('say_sentence')}
							icon="mic"
							disabled={busy}
							onpress={() => listen('sentence')}
						/>
					{/if}
				</div>
			</div>
			<div class="make">
				{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
				{#if word.trim()}
					<Button label={t('make_cards')} disabled={busy} onpress={make} />
				{/if}
			</div>
		</div>
	{/if}
	<div class="rest"></div>
	{#if !listening && !making}
		<div class="by-hand">
			<Button
				label={t('write_yourself')}
				kind="underlined"
				disabled={busy}
				onpress={writeByHand}
			/>
		</div>
	{/if}
{:else if deck && cards && chatting && cards.chat}
	<CardChat
		deckId={id}
		bind:chat={() => cards!.chat!, (changed) => cards && (cards.chat = changed)}
		onuse={(fields) => {
			chatting = false;
			if (!cards?.source) return;
			// The new version may have another example.
			cards.source.replaced ||= !sameFields(cards.fields, fields);
			cards.fields = fields;
		}}
		onclose={() => (chatting = false)}
	/>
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
		<CardBox>
			<CardFields bind:fields={cards.fields} editing={cards.editing} readonly={saving} />
		</CardBox>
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
						onpress={() => {
							if (!cards) return;
							cards.chat = openChat(cards.chat ?? null, cards.fields);
							chatting = true;
						}}
					/>
				</div>
			{/if}
		</div>
		{#if cards.failure}<Notice kind="error" text={errorText(cards.failure)} />{/if}
		<Button label={t('save_cards')} disabled={saving} onpress={save} />
	</div>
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

	.said {
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: 15px;
		font-weight: 700;
	}

	.said > div {
		display: flex;
		gap: 10px;
		align-items: center;
	}

	.said > div > :global(label) {
		flex: 1;
		min-width: 0;
	}

	.waiting {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 12px;
		padding: 24px;
		text-align: center;
	}

	.waiting b {
		margin-top: 12px;
		font-size: 18px;
	}

	.waiting p {
		overflow-wrap: anywhere;
		margin: 0;
		color: var(--muted);
		font-size: 16px;
		line-height: 1.5;
	}

	.spinner {
		display: flex;
		color: var(--accent);
		animation: spin 1s linear infinite;
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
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
