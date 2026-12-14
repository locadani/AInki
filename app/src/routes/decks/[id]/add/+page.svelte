<!-- Adding cards to a deck: what to make them from, then the check of them. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields } from '#lib/cards.ts';
	import Button from '#lib/components/Button.svelte';
	import CardFields from '#lib/components/CardFields.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';

	/** The cards on the check screen. Without them, this is the input screen. */
	interface Draft {
		/** Chosen here, so that the same save sent twice makes one note. */
		id: string;
		fields: Fields;
		editing: boolean;
		failure: string;
		/** Whether a save got no answer, so the server may have the note. */
		unsure: boolean;
	}

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const back = () => goto('/');

	let deck = $state<Deck>();
	let failed = $state(false);
	let draft = $state<Draft | null>(null);
	/** Whether the last thing done here was saving cards. */
	let saved = $state(false);
	/** While a save is on its way: what is typed then would not be sent. */
	let saving = $state(false);

	onMount(async () => {
		try {
			deck = await api<Deck>('GET', url);
		} catch {
			failed = true;
		}
	});

	function writeByHand() {
		saved = false;
		draft = {
			id: crypto.randomUUID(),
			fields: { word: '', translation: '', explanation: '' },
			editing: true,
			failure: '',
			unsure: false
		};
	}

	const save = once(async () => {
		const sending = draft;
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
		draft = null;
		saved = true;
	});

	/** The sentence about the two cards, cut where the directions go. */
	const makes = $derived(t('makes_cards').split(/(\{\w+\})/));
</script>

{#if failed}
	<Failed />
{:else if deck && !draft}
	<ScreenHeader
		title={t('add_to', { name: deck.name })}
		backLabel={t('back_to_decks')}
		onback={back}
	/>
	{#if saved}
		<div class="saved"><Notice text={t('cards_saved', { name: deck.name })} /></div>
	{/if}
	<div class="rest"></div>
	<div class="by-hand">
		<Button label={t('write_yourself')} kind="underlined" onpress={writeByHand} />
	</div>
{:else if deck && draft}
	<ScreenHeader
		title={t('cards_for', { name: deck.name })}
		backLabel={t('discard_back')}
		onback={back}
	/>
	<div class="check">
		<div class="card">
			<CardFields bind:fields={draft.fields} editing={draft.editing} readonly={saving} />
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
		<Button
			label={draft.editing ? t('done_editing') : t('edit')}
			kind="secondary"
			onpress={() => draft && (draft.editing = !draft.editing)}
		/>
		{#if draft.failure}<Notice kind="error" text={errorText(draft.failure)} />{/if}
		<Button label={t('save_cards')} onpress={save} />
	</div>
{/if}

<style>
	.saved {
		margin: 0 16px 12px;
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

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
	}
</style>
