<!-- One deck. So far only its name and what can be done with the deck itself. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { namesInside, type Deck } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;

	let deck = $state<Deck>();
	/** Every deck, for the delete warning to name those inside this one. */
	let decks: Deck[] = [];
	let failed = $state(false);

	let menuOpen = $state(false);
	/** What the "Rename deck" popup holds, while it is open. */
	let renaming = $state<{ name: string; failure: string } | null>(null);
	/** The "Delete" popup, while it is open. */
	let deleting = $state<{ inside: string[]; failure: string } | null>(null);

	onMount(async () => {
		try {
			const [one, all] = await Promise.all([
				api<Deck>('GET', url),
				api<Deck[]>('GET', '/api/decks')
			]);
			decks = all;
			deck = one;
		} catch {
			failed = true;
		}
	});

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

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
				<Button label={t('delete_deck')} kind="dangerMenu" onpress={askDelete} />
			</div>
		{/if}
	</div>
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
	.top {
		position: relative;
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
