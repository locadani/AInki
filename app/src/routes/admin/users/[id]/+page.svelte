<!-- Admin: one user, what they cost, their own limit, a reset link, suspending. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import ShareLink from '#lib/components/ShareLink.svelte';
	import Topups, { type Topup } from '#lib/components/Topups.svelte';
	import { dollars, dollarsToMicros, money } from '#lib/format.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { seen } from '#lib/seen.ts';

	interface User {
		username: string;
		suspended: boolean;
		last_seen_at: string | null;
		own_limit_micros: number | null;
		default_limit_micros: number;
		/** Spent of the free allowance this month and today, in millionths of a dollar. */
		month: number;
		today: number;
		/** What is left of the credits. */
		credits: number;
		topups: Topup[];
	}

	/** The share of the monthly limit that one day may use. */
	const DAILY = 0.05;
	const id = page.params.id;
	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	let user = $state<User>();
	let failed = $state(false);
	/** The limit as typed, and as the server has it. */
	let text = $state('');
	let savedText = $state('');
	let limitFailure = $state('');
	let limitSaved = $state(false);
	let resetUrl = $state('');
	let resetFailure = $state('');
	let statusFailure = $state('');
	let asking = $state(false);
	let askFailure = $state('');

	const read = () => api<User>('GET', `/api/admin/users/${id}`);

	// What was typed as the limit stays.
	const reload = async () => {
		try {
			user = await read();
		} catch {
			failed = true;
		}
	};

	onMount(async () => {
		try {
			user = await read();
			savedText = user.own_limit_micros === null ? '' : dollars(user.own_limit_micros);
			text = savedText;
		} catch {
			failed = true;
		}
	});

	const limit = $derived(user ? (user.own_limit_micros ?? user.default_limit_micros) : 0);
	// What the daily limit will be: an empty field means the default.
	const typed = $derived(text.trim() === '' ? user?.default_limit_micros : dollarsToMicros(text));
	const daily = (micros: number) => money(micros * DAILY);

	const saveLimit = once(async () => {
		if (!user) return;
		limitFailure = '';
		const micros = text.trim() === '' ? null : dollarsToMicros(text);
		if (text.trim() !== '' && micros === null) {
			limitFailure = 'bad_amount';
			return;
		}
		try {
			await api('PUT', `/api/admin/users/${id}/limit`, { micros });
			user.own_limit_micros = micros;
			savedText = micros === null ? '' : dollars(micros);
			text = savedText;
			limitSaved = true;
		} catch (caught) {
			limitFailure = code(caught);
		}
	});

	const makeReset = once(async () => {
		resetFailure = '';
		try {
			const { token } = await api<{ token: string }>('POST', `/api/admin/users/${id}/reset-link`);
			resetUrl = `${location.origin}/reset/${token}`;
		} catch (caught) {
			resetFailure = code(caught);
		}
	});

	async function setSuspended(suspended: boolean) {
		await api('POST', `/api/admin/users/${id}/${suspended ? 'suspend' : 'reactivate'}`);
		if (user) user.suspended = suspended;
	}

	const suspend = once(async () => {
		askFailure = '';
		try {
			await setSuspended(true);
			asking = false;
		} catch (caught) {
			askFailure = code(caught);
		}
	});

	const reactivate = once(async () => {
		statusFailure = '';
		try {
			await setSuspended(false);
		} catch (caught) {
			statusFailure = code(caught);
		}
	});
</script>

<ScreenHeader
	title={user?.username ?? ''}
	backLabel={t('back_to_users')}
	onback={() => goto('/admin/users')}
/>

{#if failed}
	<Failed />
{:else if user}
	<div class="body">
		<div class="status" class:suspended={user.suspended}>
			{user.suspended ? t('status_suspended') : seen(user.last_seen_at)}
		</div>
		<div class="spent">
			<div>
				<span>{t('user_month')}</span>
				<b>{t('amount_of', { spent: money(user.month), limit: money(limit) })}</b>
			</div>
			<div>
				<span>{t('user_today')}</span>
				<b>{t('amount_of', { spent: money(user.today), limit: daily(limit) })}</b>
			</div>
			<div>
				<span>{t('credits_left')}</span>
				<b>{money(user.credits)}</b>
			</div>
		</div>
		<Topups userId={id ?? ''} topups={user.topups} onchange={reload} />
		<hr />
		<Field
			label={t('monthly_limit')}
			type="decimal"
			placeholder={t('default_hint', { amount: money(user.default_limit_micros) })}
			hint={t('limit_hint')}
			bind:value={text}
		/>
		<div class="daily">{t('daily_limit', { amount: daily(typed ?? 0) })}</div>
		<SaveButton current={text} saved={savedText} label={t('save_limit')} onsave={saveLimit} />
		{#if limitFailure}<Notice kind="error" text={errorText(limitFailure)} />{/if}
		{#if limitSaved && text === savedText}<Notice text={t('limit_saved')} />{/if}

		<hr />
		<Button label={t('reset_link')} kind="secondary" onpress={makeReset} />
		{#if resetFailure}<Notice kind="error" text={errorText(resetFailure)} />{/if}
		{#if resetUrl}<ShareLink url={resetUrl} />{/if}
		{#if statusFailure}<Notice kind="error" text={errorText(statusFailure)} />{/if}
		{#if user.suspended}
			<Button label={t('reactivate_user')} kind="secondary" onpress={reactivate} />
		{:else}
			<Button
				label={t('suspend_user')}
				kind="dangerOutline"
				onpress={() => {
					askFailure = '';
					asking = true;
				}}
			/>
		{/if}
	</div>
{/if}

{#if asking && user}
	<Dialog
		title={t('suspend_title', { name: user.username })}
		text={t('suspend_text')}
		error={askFailure ? errorText(askFailure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (asking = false)}
		confirmLabel={t('suspend')}
		onconfirm={suspend}
		danger
	/>
{/if}

<style>
	.body {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 4px 16px 24px;
	}

	.status {
		color: var(--muted);
		font-size: 14px;
	}

	.status.suspended {
		color: var(--danger);
	}

	.spent {
		display: flex;
		flex-direction: column;
		gap: 8px;
		padding: 14px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
	}

	.spent div {
		display: flex;
		justify-content: space-between;
		gap: 12px;
	}

	.daily {
		margin-top: -6px;
		color: var(--muted);
		font-size: 14px;
	}

	hr {
		width: 100%;
		margin: 4px 0 0;
		border: 0;
		border-top: 1px solid var(--row-border);
	}
</style>
