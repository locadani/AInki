<!--
	A card changed by chat with the AI: the card as it is now on top, the messages
	below, and every earlier card to look at or rewind to. Nothing is saved here.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields, Proposal } from '#lib/cards.ts';
	import { earlierMessages, latestCard, rewound, withAnswer, type Chat } from '#lib/chat.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import AiPopup, { hasPopup } from './AiPopup.svelte';
	import Button from './Button.svelte';
	import CardBox from './CardBox.svelte';
	import CardFields from './CardFields.svelte';
	import ChatThread from './ChatThread.svelte';
	import Dialog from './Dialog.svelte';
	import Field from './Field.svelte';
	import Notice from './Notice.svelte';
	import ScreenHeader from './ScreenHeader.svelte';

	let {
		deckId,
		chat = $bindable(),
		onuse,
		onclose
	}: {
		deckId: string;
		/** Held by the screen, which keeps it if the session ends. */
		chat: Chat;
		/** The latest card is to be the screen's card. */
		onuse: (fields: Fields) => void;
		onclose: () => void;
	} = $props();

	/** The message on its way. */
	let pending = $state('');
	let failure = $state('');
	let problem = $state<ApiError | null>(null);
	/** The earlier step being looked at. */
	let looking = $state<number | null>(null);
	/** Whether the rewind is being asked about. */
	let asking = $state(false);

	const latest = $derived(latestCard(chat));

	/** Once closed, a late answer is dropped. */
	let closed = false;
	onDestroy(() => (closed = true));

	const send = once(async () => {
		const asked = chat.message.trim();
		if (!asked) return;
		failure = '';
		pending = asked;
		try {
			const url = `/api/decks/${encodeURIComponent(deckId)}/ai/regenerate`;
			const { word, translation, explanation } = await api<Proposal>('POST', url, {
				...latest,
				hints: asked,
				earlier: earlierMessages(chat)
			});
			if (!closed) chat = withAnswer(chat, asked, { word, translation, explanation });
		} catch (caught) {
			if (closed) return;
			if (hasPopup(caught)) problem = caught;
			else failure = caught instanceof ApiError ? caught.code : 'failed';
		} finally {
			pending = '';
		}
	});

	function use() {
		const fields = { ...latest };
		chat = { ...chat, left: fields };
		onuse(fields);
	}

	function rewind() {
		if (looking === null) return;
		chat = rewound(chat, looking);
		asking = false;
		looking = null;
	}

	function label(index: number): string {
		const { asked } = chat.steps[index];
		if (asked) return t('card_after', { message: asked });
		return t(index === 0 ? 'card_start' : 'card_edited');
	}
</script>

<div class="chat">
	<ScreenHeader title={t('chat_title')} backLabel={t('back')} onback={onclose} />
	{#if looking === null}
		<div class="latest">
			<CardBox><CardFields fields={latest} editing={false} /></CardBox>
		</div>
		<ChatThread steps={chat.steps} {pending} onlook={(index) => (looking = index)} />
		<div class="bottom composer">
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<Field
				label={t('chat_message')}
				hideLabel
				type="textarea"
				rows={2}
				maxlength={500}
				placeholder={t('chat_message')}
				readonly={!!pending}
				bind:value={
					() => (pending ? '' : chat.message), (value) => (chat = { ...chat, message: value })
				}
			/>
			<div class="pair">
				<div>
					<Button label={t('use_card')} kind="secondary" disabled={!!pending} onpress={use} />
				</div>
				<div>
					<Button label={t('send')} disabled={!!pending || !chat.message.trim()} onpress={send} />
				</div>
			</div>
		</div>
	{:else}
		<div class="halves">
			<CardBox>
				<b>{t('card_now')}</b>
				<CardFields fields={latest} editing={false} />
			</CardBox>
			<CardBox highlight>
				<div class="earlier">
					<b>{label(looking)}</b>
					<div>
						<Button
							label={t('rewind')}
							kind="secondary"
							icon="rewind"
							labelled
							disabled={!!pending}
							onpress={() => (asking = true)}
						/>
					</div>
				</div>
				<CardFields fields={chat.steps[looking].card} editing={false} />
			</CardBox>
		</div>
		<div class="bottom">
			<Button label={t('close')} kind="secondary" onpress={() => (looking = null)} />
		</div>
	{/if}
</div>

{#if asking}
	<Dialog
		title={t('rewind_title')}
		text={t('rewind_text')}
		cancelLabel={t('cancel')}
		oncancel={() => (asking = false)}
		confirmLabel={t('rewind')}
		onconfirm={rewind}
	/>
{/if}

{#if problem}
	<AiPopup {problem} onclose={() => (problem = null)} />
{/if}

<style>
	/* As tall as the screen, so that only the cards and the thread scroll. */
	.chat {
		display: flex;
		flex-direction: column;
		height: 100dvh;
	}

	.latest {
		flex: none;
		display: flex;
		max-height: 42dvh;
		padding: 0 16px;
	}

	.halves {
		flex: 1;
		min-height: 0;
		display: grid;
		grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
		gap: 10px;
		padding: 0 16px;
	}

	.earlier {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 8px;
		overflow-wrap: anywhere;
	}

	.earlier > div {
		flex: none;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 12px 16px 24px;
	}

	.composer {
		border-top: 1px solid var(--row-border);
	}

	.pair {
		display: flex;
		gap: 8px;
	}

	.pair > div {
		flex: 1;
	}
</style>
