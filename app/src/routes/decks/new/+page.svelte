<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import Select from '#lib/components/Select.svelte';
	import { languageName, path, rows, tree, type Deck, type Language } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { once } from '#lib/once.ts';

	let decks = $state<Deck[]>([]);
	let languages = $state<Language[]>([]);
	let loaded = $state(false);
	let loadFailed = $state(false);

	let name = $state('');
	/** The id of the deck the new one goes in; empty for a top deck. */
	let parent = $state('');
	let learning = $state('');
	let starting = $state('');
	let failure = $state('');
	/** The codes of the chosen parent's languages, once the server has said. */
	let inherited = $state<{ learning: string; starting: string }>();

	onMount(async () => {
		try {
			[decks, languages] = await Promise.all([
				api<Deck[]>('GET', '/api/decks'),
				api<Language[]>('GET', '/api/languages')
			]);
			loaded = true;
		} catch {
			loadFailed = true;
		}
	});

	$effect(() => {
		const id = parent;
		inherited = undefined;
		if (!id) return;
		api<{ learning: string; starting: string }>('GET', `/api/decks/${id}`).then(
			(deck) => {
				if (id === parent) inherited = deck;
			},
			// Only an explanation; "Create deck" will say what is wrong.
			() => {}
		);
	});

	const parents = $derived([
		{ value: '', label: t('no_other_deck') },
		...rows(tree(decks)).map(({ deck }) => ({ value: deck.id, label: path(decks, deck.id) }))
	]);

	const named = $derived(
		languages.map(({ code, english_name }) => ({
			code,
			english_name,
			name: languageName(code, english_name, language.code)
		}))
	);
	const suggestions = $derived(
		named.map((one) => one.name).sort((a, b) => a.localeCompare(b, language.code))
	);

	/** The code of the language typed, or nothing when it is none of the list. */
	function codeOf(typed: string): string {
		const text = typed.trim();
		const found =
			named.find(
				(one) =>
					one.name.toLocaleLowerCase(language.code) === text.toLocaleLowerCase(language.code)
			) ?? named.find((one) => one.english_name.toLowerCase() === text.toLowerCase());
		return found?.code ?? '';
	}

	const nameOfCode = (code: string) => named.find((one) => one.code === code)?.name ?? code;

	// The languages are in bold, so the sentence is cut where they go.
	const sentence = $derived(t('same_languages').split('{languages}'));

	const create = once(async () => {
		failure = '';
		const deck = parent
			? { name, parent_id: parent }
			: { name, learning: codeOf(learning), starting: codeOf(starting) };
		try {
			await api('POST', '/api/decks', deck);
			await goto('/');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});
</script>

<ScreenHeader title={t('new_deck')} backLabel={t('back_to_decks')} onback={() => goto('/')} />

{#if loadFailed}
	<Failed />
{:else if loaded}
	<div class="fields">
		<Field
			label={t('name')}
			placeholder={t('deck_name')}
			maxlength={100}
			autocomplete="off"
			bind:value={name}
		/>
		<Select label={t('inside')} options={parents} bind:value={parent} />
		{#if parent}
			{#if inherited}
				<p>
					{sentence[0]}<b
						>{t('language_pair', {
							learning: nameOfCode(inherited.learning),
							starting: nameOfCode(inherited.starting)
						})}</b
					>{sentence[1]}
				</p>
			{/if}
		{:else}
			<datalist id="languages">
				{#each suggestions as suggestion}
					<option value={suggestion}></option>
				{/each}
			</datalist>
			<Field
				label={t('learning_language')}
				placeholder={t('search_languages')}
				list="languages"
				autocomplete="off"
				bind:value={learning}
			/>
			<Field
				label={t('starting_language')}
				placeholder={t('search_languages')}
				list="languages"
				autocomplete="off"
				bind:value={starting}
			/>
		{/if}
	</div>

	<div class="bottom">
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		<Button label={t('create_deck')} onpress={create} />
	</div>
{/if}

<style>
	.fields {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 18px;
		padding: 12px 16px;
	}

	p {
		margin: 0;
		color: var(--muted);
		font-size: 15px;
		line-height: 1.5;
	}

	p b {
		color: var(--ink);
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 16px 16px 24px;
	}
</style>
