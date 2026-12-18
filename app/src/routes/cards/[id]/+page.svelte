<!-- One note: changing what its two cards say, and deleting them. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields } from '#lib/cards.ts';
	import { openChat, type Chat } from '#lib/chat.ts';
	import Button from '#lib/components/Button.svelte';
	import CardChat from '#lib/components/CardChat.svelte';
	import CardFields from '#lib/components/CardFields.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { draft } from '#lib/draft.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { leaving } from '#lib/leave.ts';
	import { once } from '#lib/once.ts';
	import { hasSession, session } from '#lib/session.svelte.ts';

	const id = page.params.id as string;
	const url = `/api/notes/${encodeURIComponent(id)}`;
	const key = `${session.me!.id}:card:${id}`;
	/** What was not saved when the page was reloaded or the session ended. */
	const kept = draft.load<{ fields: Fields; chat?: Chat | null }>(key);

	let deckId = $state('');
	let saved = $state<Fields>();
	let fields = $state<Fields>();
	let failed = $state(false);
	let failure = $state('');
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);
	let chat = $state<Chat | null>(kept?.chat ?? null);
	let chatting = $state(false);
	/** The "Delete" popup, while it is open. */
	let deleting = $state<{ failure: string } | null>(null);

	onMount(async () => {
		try {
			const { word, translation, explanation, deck_id } = await api<
				Fields & { deck_id: string }
			>('GET', url);
			deckId = deck_id;
			saved = { word, translation, explanation };
			fields = kept?.fields ?? { word, translation, explanation };
		} catch {
			failed = true;
		}
	});

	$effect(() => {
		if (fields) draft.save(key, { fields, chat });
	});
	// Left on purpose: with no session, the screen was taken away instead.
	onDestroy(() => {
		if (hasSession()) draft.clear(key);
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	const leaveTo = leaving();
	const leave = (replaceState = false) => leaveTo(`/decks/${deckId}`, replaceState);

	/** Sends what is on screen; with `stay`, the screen is not left after it. */
	const save = once(async (stay: boolean = false) => {
		if (!fields) return;
		failure = '';
		saving = true;
		const sent = { ...fields };
		try {
			await api('PUT', url, sent);
			saved = sent;
			// In place of this screen: "Back" must not return to it.
			if (!stay) return await leave(true);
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
			await leave(true);
		} catch (caught) {
			form.failure = code(caught);
		}
	});
</script>

{#if failed}
	<Failed />
{:else if fields && chatting && chat}
	<CardChat
		{deckId}
		bind:chat={() => chat!, (changed) => (chat = changed)}
		onuse={(used) => {
			chatting = false;
			fields = used;
			save(true);
		}}
		onclose={() => (chatting = false)}
	/>
{:else if fields}
	<ScreenHeader title={t('edit_card')} backLabel={t('back_to_deck')} onback={() => leave()} />
	<div class="fields">
		<CardFields bind:fields editing readonly={saving} rows={8} />
	</div>
	<div class="rest"></div>
	{#if failure}
		<div class="failure"><Notice kind="error" text={errorText(failure)} /></div>
	{/if}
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
			<Button
				label={t('regenerate_ai')}
				kind="secondary"
				icon="refresh"
				disabled={saving}
				onpress={() => {
					if (!fields) return;
					chat = openChat(chat, fields);
					chatting = true;
				}}
			/>
		</div>
		<div>
			<SaveButton current={fields} {saved} busy={saving} onsave={() => save()} icon />
		</div>
	</div>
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
	.fields {
		display: flex;
		flex-direction: column;
		gap: 16px;
		padding: 8px 16px;
	}

	.rest {
		flex: 1;
	}

	.failure {
		padding: 0 16px;
	}

	.buttons {
		display: flex;
		gap: 8px;
		padding: 12px 16px 24px;
	}

	.buttons > div {
		flex: 1;
	}
</style>
