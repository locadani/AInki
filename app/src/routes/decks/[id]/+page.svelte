<!-- One deck: its cards, a search in them, and what can be done with the deck itself. -->
<script lang="ts">
	import { onDestroy, onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api, apiFile } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { namesInside, type Deck } from '#lib/decks.ts';
	import { save } from '#lib/download.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { doneText, type Study } from '#lib/study.ts';

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;

	/** A note in the list: what `GET /api/decks/{id}/notes` answers. */
	interface Row {
		id: string;
		word: string;
		translation: string;
	}

	const search = (query: string) => api<Row[]>('GET', `${url}/notes?q=${encodeURIComponent(query)}`);

	let deck = $state<Deck>();
	let notes = $state<Row[]>([]);
	let query = $state('');
	let searchFailure = $state('');
	/** How many cards the deck has: what an empty search lists. */
	let total = $state(0);
	/** Whether the deck has no card at all: an empty search lists every one. */
	const empty = $derived(!query && !notes.length);
	/** Which search is the latest: an earlier one may answer after it. */
	let searches = 0;
	/** Every deck, for the delete warning to name those inside this one. */
	let decks: Deck[] = [];
	let failed = $state(false);
	/** Why "Study" could not tell what there is to study. */
	let studyFailure = $state('');
	/** What the "Nothing to study" popup says, while it is open. */
	let nothing = $state('');
	/** Why the deck could not be exported. */
	let exportFailure = $state('');
	/** Whether "{deck} exported" is showing. */
	let exported = $state(false);
	let exportedTimer: ReturnType<typeof setTimeout> | undefined;
	let left = false;
	onDestroy(() => {
		left = true;
		clearTimeout(exportedTimer);
	});

	let menuOpen = $state(false);
	/** What the "Rename deck" popup holds, while it is open. */
	let renaming = $state<{ name: string; failure: string } | null>(null);
	/** The "Delete" popup, while it is open. */
	let deleting = $state<{ inside: string[]; failure: string } | null>(null);

	onMount(async () => {
		try {
			const [one, all, found] = await Promise.all([
				api<Deck>('GET', url),
				api<Deck[]>('GET', '/api/decks'),
				search('')
			]);
			decks = all;
			notes = found;
			total = found.length;
			deck = one;
		} catch {
			failed = true;
		}
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	async function find(typed: string) {
		query = typed;
		const mine = ++searches;
		try {
			const found = await search(typed);
			if (mine !== searches) return;
			notes = found;
			if (!typed) total = found.length;
			searchFailure = '';
		} catch (caught) {
			if (mine === searches) searchFailure = code(caught);
		}
	}

	const study = once(async () => {
		studyFailure = '';
		try {
			const { card, day_start_hour } = await api<Study>('GET', `${url}/study`);
			// Not once this screen has been left for another.
			if (left || !deck) return;
			if (card) await goto(`/decks/${id}/study`);
			else nothing = doneText(deck.name, day_start_hour);
		} catch (caught) {
			studyFailure = code(caught);
		}
	});

	const exportDeck = once(async () => {
		menuOpen = false;
		exportFailure = '';
		exported = false;
		try {
			const { blob, name } = await apiFile(`${url}/export`);
			// Not once this screen has been left for another.
			if (left) return;
			save(blob, name);
			exported = true;
			exportedTimer = setTimeout(() => (exported = false), 2000);
		} catch (caught) {
			exportFailure = code(caught);
		}
	});

	function askRename() {
		menuOpen = false;
		renaming = { name: deck?.name ?? '', failure: '' };
	}

	function askDelete() {
		menuOpen = false;
		deleting = { inside: namesInside(decks, id), failure: '' };
	}

	const rename = once(async () => {
		const form = renaming;
		if (!form || !deck) return;
		form.failure = '';
		// The field can still be typed in while the name is on its way.
		const name = form.name;
		try {
			await api('PATCH', url, { name });
			deck.name = name.trim();
			// Not after "Cancel", which may have opened the popup anew.
			if (renaming === form) renaming = null;
		} catch (caught) {
			form.failure = code(caught);
		}
	});

	const remove = once(async () => {
		const form = deleting;
		if (!form) return;
		form.failure = '';
		try {
			await api('DELETE', url);
			// "Back" must not return to the deck that is gone.
			await goto('/', { replaceState: true });
		} catch (caught) {
			form.failure = code(caught);
		}
	});
</script>

{#if failed}
	<Failed />
{:else if deck}
	<div class="top">
		<ScreenHeader
			title={deck.name}
			note={total ? t(total === 1 ? 'card_count_one' : 'card_count_other', { n: total }) : undefined}
			backLabel={t('back_to_decks')}
			onback={() => goto('/')}
			onmenu={() => (menuOpen = true)}
		/>
		{#if menuOpen}
			<button
				type="button"
				class="elsewhere"
				aria-label={t('close_menu')}
				onclick={() => (menuOpen = false)}
			></button>
			<div class="menu">
				<Button
					label={t('deck_settings')}
					kind="menu"
					onpress={() => goto(`/decks/${id}/settings`)}
				/>
				<Button label={t('rename_deck')} kind="menu" onpress={askRename} />
				<Button label={t('export_deck')} kind="menu" onpress={exportDeck} />
				<Button label={t('delete_deck')} kind="dangerMenu" onpress={askDelete} />
			</div>
		{/if}
		<div class="search">
			<Field
				label={t('search_cards')}
				hideLabel
				type="search"
				placeholder={t('search_cards')}
				autocomplete="off"
				bind:value={() => query, find}
			/>
			{#if searchFailure}<Notice kind="error" text={errorText(searchFailure)} />{/if}
		</div>
	</div>

	<div class="notes" class:none={empty}>
		{#each notes as note (note.id)}
			<button type="button" onclick={() => goto(`/cards/${note.id}`)}>
				<b>{note.word}</b>
				<span>{note.translation}</span>
			</button>
		{/each}
		{#if empty}<p class="centered">{t('no_cards')}</p>{/if}
		{#if query && !notes.length}<p>{t('no_match')}</p>{/if}
	</div>
	<div class="study">
		{#if studyFailure}<Notice kind="error" text={errorText(studyFailure)} />{/if}
		{#if exportFailure}<Notice kind="error" text={errorText(exportFailure)} />{/if}
		{#if !empty}<Button label={t('study')} onpress={study} />{/if}
	</div>
{/if}

{#if exported && deck}
	<div class="toast"><Notice kind="toast" text={t('deck_exported', { name: deck.name })} /></div>
{/if}

{#if nothing}
	<Dialog
		title={t('nothing_to_study')}
		text={nothing}
		confirmLabel={t('ok')}
		onconfirm={() => (nothing = '')}
	/>
{/if}

{#if renaming}
	<Dialog
		title={t('rename_deck')}
		error={renaming.failure ? errorText(renaming.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (renaming = null)}
		confirmLabel={t('rename')}
		onconfirm={rename}
	>
		<Field
			label={t('deck_name')}
			hideLabel
			maxlength={100}
			autocomplete="off"
			bind:value={renaming.name}
		/>
	</Dialog>
{/if}

{#if deleting && deck}
	<Dialog
		title={t('delete_deck_title', { name: deck.name })}
		text={deleting.inside.length
			? t('delete_inside_text', { names: deleting.inside.join(', ') })
			: t('delete_deck_text')}
		error={deleting.failure ? errorText(deleting.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (deleting = null)}
		confirmLabel={t('delete')}
		onconfirm={remove}
		danger
	/>
{/if}

<style>
	/* The header and the search stay in sight however far the list is scrolled. */
	.top {
		position: sticky;
		top: 0;
		z-index: 2;
		background: var(--page);
	}

	.search {
		display: flex;
		flex-direction: column;
		gap: 12px;
		padding: 4px 16px 12px;
	}

	.notes {
		flex: 1;
		border-top: 1px solid var(--row-border);
	}

	.notes button {
		display: flex;
		flex-direction: column;
		gap: 2px;
		width: 100%;
		min-height: 64px;
		padding: 10px 16px;
		overflow-wrap: anywhere;
		border-bottom: 1px solid var(--row-border);
		background: #fff;
		text-align: left;
	}

	.notes b {
		font-size: 18px;
	}

	.notes span {
		color: var(--muted);
		font-size: 14px;
	}

	.notes p {
		margin: 0;
		padding: 24px 16px;
		color: var(--muted);
	}

	/* An empty deck says so in the middle of the screen. */
	.notes.none {
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.notes p.centered {
		text-align: center;
	}

	/* Stays in reach however long the list is. */
	.study {
		position: sticky;
		bottom: 0;
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
		border-top: 1px solid var(--row-border);
		background: var(--page);
	}

	.toast {
		position: fixed;
		right: 0;
		bottom: 24px;
		left: 0;
		z-index: 3;
		box-sizing: border-box;
		max-width: 480px;
		margin: 0 auto;
		padding: 0 16px;
	}

	.elsewhere {
		position: fixed;
		inset: 0;
		z-index: 1;
		background: transparent;
	}

	.menu {
		position: absolute;
		top: 60px;
		right: 12px;
		z-index: 2;
		width: 200px;
		overflow: hidden;
		border: 1px solid var(--border);
		border-radius: 14px;
		background: #fff;
		box-shadow: 0 8px 24px #14213d33;
	}
</style>
