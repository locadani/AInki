<!-- What the user has left: of the free allowance, and of their credits. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { api } from '#lib/api.ts';
	import { day, money } from '#lib/format.ts';
	import { t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import Button from './Button.svelte';
	import Dialog from './Dialog.svelte';

	/** Money in millionths of a dollar. */
	interface Allowance {
		month_limit: number;
		left_month: number;
		day_limit: number;
		left_today: number;
		credits: number;
		/** In the order they are used. */
		topups: { left_micros: number; last_day: string | null }[];
	}

	let allowance = $state<Allowance>();
	let open = $state(false);

	// Without an answer there is no box: the rest of the screen still works.
	onMount(async () => {
		try {
			allowance = await api<Allowance>('GET', '/api/me/allowance');
		} catch {
			allowance = undefined;
		}
	});

	const leftOf = (left: number, limit: number) =>
		t('left_of', { left: money(left), limit: money(limit) });

	const rows = $derived(
		allowance
			? [
					...allowance.topups.map((topup) => ({
						label: topup.last_day
							? t('until_day', { day: day(topup.last_day, language.code) })
							: t('no_expiry'),
						value: money(topup.left_micros)
					})),
					{ label: t('total'), value: money(allowance.credits) }
				]
			: []
	);
</script>

{#if allowance}
	<div class="box">
		<div>
			<span>{t('free_month')}</span>
			<b>{leftOf(allowance.left_month, allowance.month_limit)}</b>
		</div>
		<div>
			<span>{t('free_today')}</span>
			<b>{leftOf(allowance.left_today, allowance.day_limit)}</b>
		</div>
		{#if allowance.credits > 0}
			<hr />
			<div>
				<span>{t('credits')}</span>
				<b>{money(allowance.credits)}</b>
			</div>
			<Button label={t('credit_details')} kind="secondary" onpress={() => (open = true)} />
		{/if}
	</div>
{/if}

{#if open}
	<Dialog
		title={t('your_credits')}
		{rows}
		confirmLabel={t('ok')}
		onconfirm={() => (open = false)}
	/>
{/if}

<style>
	.box {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 14px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
	}

	.box > div {
		display: flex;
		justify-content: space-between;
		gap: 12px;
	}

	hr {
		width: 100%;
		margin: 0;
		border: 0;
		border-top: 1px solid var(--row-border);
	}
</style>
