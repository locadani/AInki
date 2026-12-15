<!--
	Another version of a card from the AI: ask with hints, wait, then keep the old
	one or replace it. Nothing is saved here.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
	import { ApiError, api } from '#lib/api.ts';
	import type { Fields, Proposal } from '#lib/cards.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import AiPopup, { hasPopup } from './AiPopup.svelte';
	import Dialog from './Dialog.svelte';
	import Field from './Field.svelte';

	let {
		deckId,
		current,
		hints = $bindable(''),
		onaccept,
		onclose
	}: {
		deckId: string;
		current: Fields;
		/** Held by the screen, which keeps it if the session ends. */
		hints?: string;
		onaccept: (fields: Fields) => void;
		onclose: () => void;
	} = $props();

	let step = $state<'ask' | 'busy' | Fields>('ask');
	let failure = $state('');
	let problem = $state<ApiError | null>(null);

	/** Once closed, a late answer is dropped. */
	let closed = false;
	onDestroy(() => (closed = true));

	async function regenerate() {
		failure = '';
		step = 'busy';
		try {
			const url = `/api/decks/${encodeURIComponent(deckId)}/ai/regenerate`;
			const { word, translation, explanation } = await api<Proposal>('POST', url, {
				...current,
				hints
			});
			if (!closed) step = { word, translation, explanation };
		} catch (caught) {
			if (closed) return;
			step = 'ask';
			if (hasPopup(caught)) problem = caught;
			else failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	}

	function close() {
		hints = '';
		onclose();
	}

	function replace(fields: Fields) {
		onaccept(fields);
		close();
	}
</script>

{#if problem}
	<AiPopup {problem} onclose={() => (problem = null)} />
{:else if step === 'ask'}
	<Dialog
		title={t('regenerate_title')}
		text={t('regenerate_text')}
		error={failure ? errorText(failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={close}
		confirmLabel={t('regenerate')}
		onconfirm={regenerate}
	>
		<Field
			label={t('hints')}
			type="textarea"
			maxlength={500}
			placeholder={t('hints_placeholder')}
			bind:value={hints}
		/>
	</Dialog>
{:else if step === 'busy'}
	<Dialog title={t('regenerating')} cancelLabel={t('cancel')} oncancel={close} />
{:else}
	{@const fields = step}
	<Dialog
		title={t('replace_title')}
		headline={fields.word}
		sub={fields.translation}
		text={fields.explanation}
		cancelLabel={t('keep_old')}
		oncancel={close}
		confirmLabel={t('replace')}
		onconfirm={() => replace(fields)}
	/>
{/if}
