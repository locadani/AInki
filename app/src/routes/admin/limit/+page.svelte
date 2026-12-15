<!-- Admin: the monthly limit of everybody who has none of their own. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { dollars, dollarsToMicros, money } from '#lib/format.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';

	let saved = $state<string>();
	let failed = $state(false);
	let text = $state('');
	let failure = $state('');

	onMount(async () => {
		try {
			const { micros } = await api<{ micros: number }>('GET', '/api/admin/default-limit');
			saved = dollars(micros);
			text = saved;
		} catch {
			failed = true;
		}
	});

	// A limit that cannot be read counts as none, as the daily one then is $0.00.
	const daily = $derived(money((dollarsToMicros(text) ?? 0) * 0.05));

	const save = once(async () => {
		failure = '';
		const micros = dollarsToMicros(text);
		if (micros === null) {
			failure = 'bad_amount';
			return;
		}
		try {
			await api('PUT', '/api/admin/default-limit', { micros });
			await goto('/account');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});
</script>

<ScreenHeader
	title={t('default_limit')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

{#if failed}
	<Failed />
{:else if saved !== undefined}
	<div class="body">
		<p>{t('default_limit_text')}</p>
		<Field label={t('monthly_limit')} type="decimal" bind:value={text} />
		<div class="daily">{t('daily_limit', { amount: daily })}</div>
	</div>
	<div class="bottom">
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		<SaveButton current={text} {saved} onsave={save} />
	</div>
{/if}

<style>
	.body {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 8px 16px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
	}

	.daily {
		margin-top: -6px;
		color: var(--muted);
		font-size: 14px;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
	}
</style>
