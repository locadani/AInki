<!--
	Adding cards to a deck: what to make them from, then the check of them. A word
	the deck already has is shown first, and its cards can be opened: both are steps
	of this screen, each an entry of the history, so that "back" leaves one.
-->
<script lang="ts">
	import { onDestroy, onMount, untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields, Note, Proposal } from '#lib/cards.ts';
	import { latestCard, startByHand, startChat, type Chat } from '#lib/chat.ts';
	import AiPopup, { hasPopup } from '#lib/components/AiPopup.svelte';
	import Button from '#lib/components/Button.svelte';
	import CardChat from '#lib/components/CardChat.svelte';
	import CardScreen from '#lib/components/CardScreen.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import RoundButton from '#lib/components/RoundButton.svelte';
	import SameWord from '#lib/components/SameWord.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { draft } from '#lib/draft.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { VOICE } from '#lib/features.ts';
	import { record, type Recording } from '#lib/recorder.ts';
	import { hasSession, session } from '#lib/session.svelte.ts';

	/** The cards on the check screen. Without them, this is the input screen. */
	interface Cards {
		/** Chosen here, so that the same save sent twice makes one note. */
		id: string;
		/** What the cards say, and the chat that changes it. */
		chat: Chat;
		failure: string;
		/** Whether a save got no answer, so the server may have the note. */
		unsure: boolean;
	}

	/** What of this screen outlives a reload or an ended session. */
	interface Kept {
		word: string;
		sentence: string;
		cards: Pick<Cards, 'id' | 'chat'> | null;
	}

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const back = () => goto('/');
	const key = `${session.me!.id}:add:${id}`;
	const kept = draft.load<Kept>(key);

	let deck = $state<Deck>();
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
	/** While the deck is searched for the word. */
	let checking = $state(false);
	/** Nothing is typed or tapped while one of these runs. */
	const busy = $derived(checking || making || hearing);
	/** The cards of the deck that already have the word. */
	let found = $state<Note[]>([]);
	/** The word they have. */
	let foundFor = '';
	/** Whether the cards found still go with what the screen shows. */
	const current = () => found.length > 0 && word === foundFor && !making && !cards;
	const listing = $derived(!!page.state.same && current());
	/** The card of the list that is open. */
	const opened = $derived(listing ? found.find((note) => note.id === page.state.card)?.id : undefined);

	// "Forward", "back" or a reload can arrive at a step that is no more: its list
	// or its card is gone. It is passed over. Only the arrival is looked at.
	$effect(() => {
		const { same, card } = page.state;
		untrack(() => {
			if (same && (!current() || (card && !found.some((note) => note.id === card)))) history.back();
		});
	});

	/** Shows a step of this screen: the list, or one of its cards. */
	const step = (card?: string) =>
		goto('', { shallow: true, persistState: true, state: { same: true, card } });
	/** Whether the last thing done here was saving cards. */
	let saved = $state(false);
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);

	$effect(() => {
		draft.save(key, {
			word,
			sentence,
			cards: cards && { id: cards.id, chat: cards.chat }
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
			deck = await api<Deck>('GET', url);
		} catch {
			failed = true;
		}
	});

	function check(chat: Chat) {
		cards = { id: crypto.randomUUID(), chat, failure: '', unsure: false };
	}

	function writeByHand() {
		saved = false;
		failure = '';
		check(startByHand());
	}

	/** Shows the cards that already have the word; without any, makes new ones. */
	const lookUp = once(async () => {
		saved = false;
		failure = '';
		checking = true;
		try {
			const same = await api<Note[]>(
				'GET',
				`${url}/notes/same?word=${encodeURIComponent(word.trim())}`
			);
			// The screen went while the server was asked.
			if (left) return;
			if (same.length) {
				found = same;
				foundFor = word;
				await step();
				return;
			}
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
			return;
		} finally {
			checking = false;
		}
		await make();
	});

	/** From the list: back to the input, which shows the cards being made. */
	const makeAnother = once(async () => {
		history.back();
		await make();
	});

	/** Whether the card is still the screen, for an answer that comes late. */
	const open = (id: string) => !left && page.state.card === id;

	function keep(id: string, fields: Fields) {
		found = found.map((note) => (note.id === id ? { ...note, ...fields } : note));
		if (open(id)) history.back();
	}

	function drop(id: string) {
		found = found.filter((note) => note.id !== id);
		// With no card left there is no list to go back to.
		if (open(id)) history.go(found.length ? -1 : -2);
		// Answered late, on the list: it has just lost its last card.
		else if (!left && !found.length && page.state.same && !page.state.card) history.back();
	}

	const make = once(async () => {
		const given = { word: word.trim(), sentence: sentence.trim() };
		saved = false;
		failure = '';
		making = true;
		try {
			const { word, translation, explanation } = await api<Proposal>('POST', `${url}/ai/card`, given);
			check(startChat({ word, translation, explanation }));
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

	const save = once(async () => {
		const sending = cards;
		if (!sending) return;
		sending.failure = '';
		saving = true;
		const fields = { ...latestCard(sending.chat) };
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

</script>

{#if failed}
	<Failed />
{:else if opened}
	<CardScreen
		noteId={opened}
		backLabel={t('back_to_cards')}
		onback={() => history.back()}
		onsaved={(_deck, fields, noteId) => keep(noteId, fields)}
		ondeleted={(_deck, noteId) => drop(noteId)}
	/>
{:else if deck && !cards && listing}
	<div class="same">
		<ScreenHeader
			title={t('add_to', { name: deck.name })}
			backLabel={t('back_to_word')}
			onback={() => history.back()}
		/>
		<div class="found">
			<h2>{t('already_in_deck')}</h2>
			<p class="explanation">{t('already_in_deck_hint')}</p>
			{#each found as note (note.id)}
				<SameWord
					fields={note}
					onpress={() => step(note.id)}
				/>
			{/each}
		</div>
		<div class="another">
			<Button label={t('make_new_card')} onpress={makeAnother} />
		</div>
	</div>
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
						grows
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
					<Button label={t('make_cards')} disabled={busy} onpress={lookUp} />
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
{:else if deck && cards}
	<CardChat
		deckId={id}
		bind:chat={() => cards!.chat, (changed) => cards && (cards.chat = changed)}
		title={t('cards_for', { name: deck.name })}
		backLabel={t('discard_back')}
		onback={back}
		locked={saving}
	>
		{#snippet footer(_card, waiting)}
			{#if cards?.failure}<Notice kind="error" text={errorText(cards.failure)} />{/if}
			<Button label={t('save_cards')} disabled={saving || waiting} onpress={save} />
		{/snippet}
	</CardChat>
{/if}

{#if problem}
	<AiPopup {problem} onclose={() => (problem = null)} />
{/if}

<style>
	.saved {
		margin: 0 16px 12px;
	}

	/* As tall as the screen, so that only the cards scroll. */
	.same {
		display: flex;
		flex-direction: column;
		height: 100dvh;
	}

	.found {
		flex: 1;
		min-height: 0;
		overflow: auto;
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 12px 16px;
	}

	h2 {
		margin: 0;
		font-size: 22px;
		line-height: 1.35;
	}

	.another {
		padding: 12px 16px 24px;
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

</style>
