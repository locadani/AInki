<!-- Admin: a link to invite one person, and the same link as a QR code. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import QrCode from '#lib/components/QrCode.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import ShareLink from '#lib/components/ShareLink.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { dateLocale } from '#lib/period.ts';
	import { once } from '#lib/once.ts';

	let days = $state('7');
	let failure = $state('');
	let invitation = $state<{ url: string; expires: Date }>();

	const create = once(async () => {
		failure = '';
		const count = /^\d+$/.test(days) ? Number(days) : 0;
		if (count < 1 || count > 365) {
			failure = 'bad_days';
			return;
		}
		try {
			const made = await api<{ token: string; expires_at: string }>('POST', '/api/admin/invites', {
				days: count
			});
			invitation = {
				url: `${location.origin}/invite/${made.token}`,
				expires: new Date(made.expires_at)
			};
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});

	const expiresOn = (date: Date) =>
		date.toLocaleDateString(dateLocale(language.code), { day: 'numeric', month: 'long', year: 'numeric' });
</script>

<ScreenHeader
	title={t('invite_user')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

<div class="body">
	{#if invitation}
		<QrCode value={invitation.url} label={t('qr_label')} />
		<ShareLink
			url={invitation.url}
			note={t('works_once', { date: expiresOn(invitation.expires) })}
		/>
	{:else}
		<p>{t('invite_text')}</p>
		<Field label={t('invite_days')} type="numeric" bind:value={days} />
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		<Button label={t('create_invitation')} onpress={create} />
	{/if}
</div>

<style>
	.body {
		display: flex;
		flex-direction: column;
		gap: 16px;
		padding: 8px 16px 24px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
	}
</style>
