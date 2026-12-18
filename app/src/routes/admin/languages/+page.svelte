<!-- Admin: what the AI is also told when it makes a card for one learning language. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Combobox from '#lib/components/Combobox.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { languageChoices, type Language } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';

	let languages = $state<Language[]>([]);
	let loadFailed = $state(false);
	let typed = $state('');
	/** Every language something is written for. */
	let written = $state<{ language: string; instructions: string }[]>([]);
	/** What the server has for the chosen language, once it has said. */
	let stored = $state<{ code: string; instructions: string }>();
	let instructions = $state('');
	let failure = $state('');
	let saved = $state(false);
	let saving = $state(false);
	/** Whether the delete is being asked about. */
	let deleting = $state(false);

	const choices = $derived(languageChoices(languages, language.code));
	const code = $derived(choices.codeOf(typed));
	const path = (code: string) => `/api/admin/languages/${encodeURIComponent(code)}/instructions`;
	const failed = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	onMount(async () => {
		try {
			[written, languages] = await Promise.all([
				api<typeof written>('GET', '/api/admin/language-instructions'),
				api<Language[]>('GET', '/api/languages')
			]);
		} catch {
			loadFailed = true;
		}
	});

	$effect(() => {
		const chosen = code;
		stored = undefined;
		failure = '';
		saved = false;
		if (!chosen) return;
		api<{ instructions: string }>('GET', path(chosen)).then(
			(answer) => {
				// Another language may have been chosen meanwhile.
				if (chosen !== code) return;
				instructions = answer.instructions;
				stored = { code: chosen, instructions };
			},
			(caught) => {
				if (chosen === code) failure = failed(caught);
			}
		);
	});

	async function remove() {
		deleting = false;
		instructions = '';
		// Saving nothing is what removes them.
		await save();
	}

	async function save() {
		const sending = { code, instructions };
		failure = '';
		saved = false;
		saving = true;
		try {
			await api('PUT', path(sending.code), { instructions: sending.instructions });
			written = await api<typeof written>('GET', '/api/admin/language-instructions');
			if (sending.code !== code) return;
			stored = sending;
			saved = true;
		} catch (caught) {
			failure = failed(caught);
		} finally {
			saving = false;
		}
	}
</script>

<ScreenHeader
	title={t('language_instructions')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

{#if loadFailed}
	<Failed />
{:else if languages.length}
	<div class="body">
		<p>{t('language_instructions_text')}</p>
		<Combobox
			label={t('language')}
			placeholder={t('search_languages')}
			options={choices.names}
			bind:value={typed}
		/>
		{#if stored}
			<Field
				label={t('instructions')}
				type="textarea"
				rows={10}
				maxlength={10000}
				readonly={saving}
				bind:value={instructions}
			/>
		{/if}
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		{#if saved && instructions === stored?.instructions}
			<Notice text={t('instructions_saved')} />
		{/if}
		{#if stored}
			<div class="actions">
				{#if stored.instructions}
					<div>
						<Button
							label={t('delete')}
							kind="dangerOutline"
							disabled={saving}
							onpress={() => (deleting = true)}
						/>
					</div>
				{/if}
				<div>
					<SaveButton current={instructions} saved={stored.instructions} busy={saving} onsave={save} />
				</div>
			</div>
		{/if}
		{#if written.length}
			<h2>{t('saved_instructions')}</h2>
			{#each written as one (one.language)}
				<button
					type="button"
					class="written"
					disabled={saving}
					onclick={() => (typed = choices.nameOf(one.language))}
				>
					<b>{choices.nameOf(one.language)}</b>
					<span>{one.instructions}</span>
				</button>
			{/each}
		{/if}
	</div>
{/if}

{#if deleting}
	<Dialog
		title={t('delete_instructions_title', { name: choices.nameOf(code) })}
		text={t('delete_instructions_text')}
		cancelLabel={t('cancel')}
		oncancel={() => (deleting = false)}
		confirmLabel={t('delete')}
		onconfirm={remove}
		danger
	/>
{/if}

<style>
	.body {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 8px 16px 24px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
	}

	.actions {
		display: flex;
		gap: 10px;
	}

	.actions > div {
		flex: 1;
	}

	h2 {
		margin: 12px 0 0;
		font-size: 18px;
	}

	.written {
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 12px 14px;
		border: 1.5px solid var(--border);
		border-radius: 12px;
		background: #fff;
		font-size: 16px;
		text-align: left;
	}

	/* The start of it: the whole text shows in the box above. */
	.written span {
		display: -webkit-box;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		overflow: hidden;
		overflow-wrap: anywhere;
		color: var(--muted);
		font-size: 14px;
		line-height: 1.4;
	}
</style>
