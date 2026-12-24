<!-- One note: changing what its two cards say, and deleting them. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields } from '#lib/cards.ts';
	import { latestCard, startChat, type Chat } from '#lib/chat.ts';
	import { draft } from '#lib/draft.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { hasSession, session } from '#lib/session.svelte.ts';
	import Button from './Button.svelte';
	import CardChat from './CardChat.svelte';
	import Dialog from './Dialog.svelte';
	import Failed from './Failed.svelte';
	import Notice from './Notice.svelte';
	import SaveButton from './SaveButton.svelte';
	import ScreenHeader from './ScreenHeader.svelte';

	let {
		noteId,
		backLabel,
		failedBackLabel = backLabel,
		onback,
		onsaved,
		ondeleted
	}: {
		noteId: string;
		backLabel: string;
		/** For "<" on a card that could not be loaded, if it leads elsewhere. */
		failedBackLabel?: string;
		/** Each is given the card's deck, empty if the card could not be loaded:
		 * where to go is the screen's to say. A save
		 * or a delete may be answered after this screen has gone, so they also name
		 * the card. */
		onback: (deckId: string) => void;
		onsaved: (deckId: string, fields: Fields, noteId: string) => void | Promise<void>;
		ondeleted: (deckId: string, noteId: string) => void | Promise<void>;
	} = $props();

	// Given once: another card is another screen.
	// svelte-ignore state_referenced_locally
	const id = noteId;
	const url = `/api/notes/${encodeURIComponent(id)}`;
	const key = `${session.me!.id}:card:${id}`;
	/** What was not saved when the page was reloaded or the session ended. */
	const kept = draft.load<{ chat: Chat }>(key);

	let deckId = $state('');
	let saved = $state<Fields>();
	/** What the card says, and the chat that changes it. */
	let chat = $state<Chat>();
	let failed = $state(false);
	let failure = $state('');
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);
	/** The "Delete" popup, while it is open. */
	let deleting = $state<{ failure: string } | null>(null);

	onMount(async () => {
		try {
			const { word, translation, explanation, deck_id } = await api<
				Fields & { deck_id: string }
			>('GET', url);
			deckId = deck_id;
			saved = { word, translation, explanation };
			chat = kept?.chat ?? startChat(saved);
		} catch {
			failed = true;
		}
	});

	$effect(() => {
		if (chat) draft.save(key, { chat });
	});
	// Left on purpose: with no session, the screen was taken away instead.
	onDestroy(() => {
		if (hasSession()) draft.clear(key);
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	const save = once(async () => {
		if (!chat) return;
		failure = '';
		saving = true;
		const sent = { ...latestCard(chat) };
		try {
			await api('PUT', url, sent);
			saved = sent;
			return await onsaved(deckId, sent, id);
		} catch (caught) {
			failure = code(caught);
		}
		saving = false;
	});

	const remove = once(async () => {
		const form = deleting;
		if (!form) return;
		form.failure = '';
		try {
			await api('DELETE', url);
			await ondeleted(deckId, id);
		} catch (caught) {
			form.failure = code(caught);
		}
	});
</script>

{#if failed}
	<ScreenHeader title={t('edit_card')} backLabel={failedBackLabel} onback={() => onback(deckId)} />
	<Failed />
{:else if chat}
	<CardChat
		{deckId}
		bind:chat={() => chat!, (changed) => (chat = changed)}
		title={t('edit_card')}
		{backLabel}
		onback={() => onback(deckId)}
		locked={saving}
	>
		{#snippet footer(card, waiting)}
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<div class="buttons">
				<div>
					<Button
						label={t('delete_card')}
						kind="dangerOutline"
						icon="trash"
						onpress={() => (deleting = { failure: '' })}
					/>
				</div>
				<div>
					<SaveButton current={card} {saved} busy={saving || waiting} onsave={save} icon />
				</div>
			</div>
		{/snippet}
	</CardChat>
{/if}

{#if deleting}
	<Dialog
		title={t('delete_card_title')}
		text={t('delete_card_text')}
		error={deleting.failure ? errorText(deleting.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (deleting = null)}
		confirmLabel={t('delete')}
		onconfirm={remove}
		danger
	/>
{/if}

<style>
	.buttons {
		display: flex;
		gap: 8px;
	}

	.buttons > div {
		flex: 1;
	}
</style>
