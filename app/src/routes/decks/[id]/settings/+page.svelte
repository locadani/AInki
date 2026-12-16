<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import SettingsFields from '#lib/components/SettingsFields.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { asTyped, toSettings, type Settings } from '#lib/settings.ts';

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const back = () => goto(`/decks/${id}`);

	let name = $state('');
	let saved = $state<ReturnType<typeof asTyped>>();
	let form = $state<ReturnType<typeof asTyped>>();
	let failed = $state(false);
	let failure = $state('');
	/** The one explanation that shows. */
	let tip = $state('');

	onMount(async () => {
		try {
			const [deck, settings] = await Promise.all([
				api<Deck>('GET', url),
				api<Settings>('GET', `${url}/settings`)
			]);
			name = deck.name;
			saved = asTyped(settings);
			form = asTyped(settings);
		} catch {
			failed = true;
		}
	});

	const save = once(async () => {
		if (!form) return;
		failure = '';
		const settings = toSettings(form);
		if (!settings) {
			failure = 'empty_fields';
			return;
		}
		try {
			await api('PUT', `${url}/settings`, settings);
			await back();
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});
</script>

{#if failed}
	<Failed />
{:else if form}
	<div class="screen">
		<ScreenHeader
			title={t('settings_title', { name })}
			backLabel={t('back_to_deck')}
			onback={back}
		/>

		<div class="settings">
			<SettingsFields bind:form bind:tip />
		</div>

		<div class="bottom">
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<SaveButton current={form} {saved} onsave={save} />
		</div>
	</div>

	{#if tip}
		<button
			type="button"
			class="elsewhere"
			aria-label={t('close_explanation')}
			onclick={() => (tip = '')}
		></button>
	{/if}
{/if}

<style>
	/* The settings scroll, and "Save" stays in sight. */
	.screen {
		display: flex;
		flex-direction: column;
		height: 100dvh;
	}

	.settings {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 14px;
		min-height: 0;
		overflow: auto;
		padding: 4px 16px 20px;
	}

	/* A column that scrolls would otherwise squeeze what is in it. */
	.settings > :global(*) {
		flex-shrink: 0;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
		border-top: 1px solid var(--row-border);
	}

	.elsewhere {
		position: fixed;
		inset: 0;
		z-index: 1;
		background: transparent;
	}
</style>
