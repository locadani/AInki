<!-- The screen of one card, opened from the deck. -->
<script lang="ts">
	import { page } from '$app/state';
	import CardScreen from '#lib/components/CardScreen.svelte';
	import { t } from '#lib/i18n/index.ts';
	import { leaving } from '#lib/leave.ts';

	const leaveTo = leaving();
	const leave = (deckId: string, replaceState = false) =>
		leaveTo(`/decks/${deckId}`, replaceState);
</script>

<CardScreen
	noteId={page.params.id as string}
	backLabel={t('back_to_deck')}
	onback={(deckId) => leave(deckId)}
	onsaved={(deckId) => leave(deckId, true)}
	ondeleted={(deckId) => leave(deckId, true)}
/>
