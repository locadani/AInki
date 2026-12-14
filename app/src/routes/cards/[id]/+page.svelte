<!-- One note: changing what its two cards say, and deleting them. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { afterNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields } from '#lib/cards.ts';
	import Button from '#lib/components/Button.svelte';
	import CardFields from '#lib/components/CardFields.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';

	const url = `/api/notes/${encodeURIComponent(page.params.id as string)}`;

	let deckId = '';
	let saved = $state<Fields>();
	let fields = $state<Fields>();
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
			fields = { word, translation, explanation };
		} catch {
			failed = true;
		}
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	/** The screen that comes just before this one in the history, if known. */
	let previous: string | undefined;
	afterNavigate((navigation) => {
		// After going back to this screen, `from` is ahead in the history, not behind.
		const ahead = navigation.type === 'popstate' && (navigation.delta ?? 0) < 0;
		previous = ahead ? undefined : navigation.from?.url.pathname;
	});

	let left = false;
	onDestroy(() => (left = true));

	/**
	 * To the deck: back to it if this screen was opened from there, so that it is
	 * in the history once. Only once, and not if this screen was already left.
	 */
	async function leave(replaceState = false) {
		if (left) return;
		left = true;
		const deck = `/decks/${deckId}`;
		if (previous === deck) history.back();
		else await goto(deck, { replaceState });
	}

	const save = once(async () => {
		if (!fields) return;
		failure = '';
		saving = true;
		try {
			await api('PUT', url, fields);
			// In place of this screen: "Back" must not return to it.
			await leave(true);
		} catch (caught) {
			saving = false;
			failure = code(caught);
		}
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
		<div><SaveButton current={fields} {saved} onsave={save} icon /></div>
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
