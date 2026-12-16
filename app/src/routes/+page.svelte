<!-- The decks. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import DeckRow from '#lib/components/DeckRow.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import { rows, tree, type ListedDeck } from '#lib/decks.ts';
	import { t } from '#lib/i18n/index.ts';

	/** Which decks show those inside them: only how the list looks on this device. */
	const OPEN = 'open_decks';

	function storedOpen(): string[] {
		try {
			const ids: unknown = JSON.parse(localStorage.getItem(OPEN) ?? '[]');
			return Array.isArray(ids) ? ids : [];
		} catch {
			return [];
		}
	}

	let decks = $state<ListedDeck[]>();
	let failed = $state(false);
	let open = $state(storedOpen());

	onMount(async () => {
		try {
			decks = await api<ListedDeck[]>('GET', '/api/decks');
		} catch {
			failed = true;
		}
	});

	function toggle(id: string) {
		open = open.includes(id) ? open.filter((other) => other !== id) : [...open, id];
		localStorage.setItem(OPEN, JSON.stringify(open));
	}

	const newDeck = () => goto('/decks/new');
</script>

<img class="logo" src="/logo.svg" alt="AInki" />

<header>
	<h1>{t('decks')}</h1>
	<div>
		<Button label={t('new_deck')} kind="link" onpress={newDeck} />
		<button type="button" aria-label={t('account')} onclick={() => goto('/account')}>
			<Icon name="circle-user" size={26} />
		</button>
	</div>
</header>

{#if failed}
	<Failed />
{:else if decks?.length === 0}
	<div class="empty">
		<b>{t('no_decks')}</b>
		<p>{t('no_decks_text')}</p>
		<div><Button label={t('new_deck')} onpress={newDeck} /></div>
	</div>
{:else if decks}
	<div class="list">
		{#each rows(tree(decks), open) as { deck, level } (deck.id)}
			<DeckRow
				name={deck.name}
				{level}
				hasChildren={deck.children.length > 0}
				expanded={open.includes(deck.id)}
				counts={deck.counts}
				ontoggle={() => toggle(deck.id)}
				onopen={() => goto(`/decks/${deck.id}`)}
				onadd={() => goto(`/decks/${deck.id}/add`)}
			/>
		{/each}
	</div>
{/if}

<style>
	.logo {
		align-self: flex-start;
		height: 44px;
		margin: 20px 16px 0;
	}

	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 12px 16px 12px;
	}

	header div {
		display: flex;
		align-items: center;
		gap: 4px;
	}

	h1 {
		margin: 0;
		font-size: 28px;
	}

	/* Not the "New deck" one, which `Button` styles. */
	header div > button:last-child {
		display: flex;
		align-items: center;
		justify-content: center;
		/* "New deck" takes all the width it can get. */
		flex: none;
		width: 44px;
		height: 44px;
		border-radius: 12px;
		background: transparent;
	}

	.list {
		border-top: 1px solid var(--row-border);
	}

	.empty {
		flex: 1;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 8px;
		padding: 24px;
		text-align: center;
	}

	.empty b {
		font-size: 22px;
	}

	.empty p {
		margin: 0;
		color: var(--muted);
		font-size: 16px;
		line-height: 1.5;
	}

	.empty div {
		margin-top: 12px;
	}
</style>
