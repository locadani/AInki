<!-- Admin: a link to invite one person, and the same link as a QR code. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import QrCode from '#lib/components/QrCode.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import Select from '#lib/components/Select.svelte';
	import ShareLink from '#lib/components/ShareLink.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { dateLocale } from '#lib/period.ts';
	import { once } from '#lib/once.ts';

	/** One invitation in the list: what `GET /api/admin/invites` answers. */
	interface Listed {
		id: string;
		name: string | null;
		expires_at: string;
		accepted_by: string | null;
		status: 'pending' | 'expired' | 'accepted';
	}

	const statuses = ['all', 'pending', 'expired', 'accepted'];
	/** No emojis or other symbols. The server checks the same. */
	const nameCharacters = /^[\p{Alphabetic}\p{N}\s\x21-\x2f\x3a-\x40\x5b-\x60\x7b-\x7e’\u0300-\u036f]+$/u;

	let name = $state('');
	let days = $state('7');
	let failure = $state('');
	let invitation = $state<{ id: string; url: string; expires: Date }>();

	/** What the server answers for a link it has just made. */
	interface Made {
		id: string;
		token: string;
		expires_at: string;
	}

	/** Puts a new link on the screen: the only time it can be seen. */
	function show(made: Made) {
		invitation = {
			id: made.id,
			url: `${location.origin}/invite/${made.token}`,
			expires: new Date(made.expires_at)
		};
	}

	const create = once(async () => {
		failure = '';
		if (!nameCharacters.test(name.trim())) {
			failure = 'bad_invite_name';
			return;
		}
		const count = /^\d+$/.test(days) ? Number(days) : 0;
		if (count < 1 || count > 365) {
			failure = 'bad_days';
			return;
		}
		try {
			show(await api<Made>('POST', '/api/admin/invites', { name, days: count }));
			await load();
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});

	let status = $state('all');
	let invites = $state<Listed[]>();
	let listFailure = $state('');
	/** Which request is the latest: an earlier one may answer after it. */
	let asked = 0;

	async function load() {
		const mine = ++asked;
		try {
			const query = status === 'all' ? '' : `?status=${status}`;
			const found = await api<Listed[]>('GET', `/api/admin/invites${query}`);
			if (mine !== asked) return;
			invites = found;
			listFailure = '';
		} catch (caught) {
			if (mine === asked) listFailure = caught instanceof ApiError ? caught.code : 'failed';
		}
	}

	onMount(load);

	/** What the "Extend" popup holds, while it is open. */
	let extending = $state<{ invite: Listed; days: string; failure: string } | null>(null);

	const extend = once(async () => {
		const form = extending;
		if (!form) return;
		form.failure = '';
		const count = /^\d+$/.test(form.days) ? Number(form.days) : 0;
		if (count < 1 || count > 365) {
			form.failure = 'bad_days';
			return;
		}
		try {
			await api('POST', `/api/admin/invites/${form.invite.id}/extend`, { days: count });
			// Not after "Cancel", which may have opened the popup anew.
			if (extending === form) extending = null;
			await load();
		} catch (caught) {
			form.failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});

	/** What the "New link" or "Revoke" popup asks about, while it is open. */
	let confirming = $state<{ action: 'new_link' | 'revoke'; invite: Listed; failure: string } | null>(
		null
	);

	const confirm = once(async () => {
		const form = confirming;
		if (!form) return;
		form.failure = '';
		const path = `/api/admin/invites/${form.invite.id}`;
		try {
			if (form.action === 'new_link') {
				show(await api<Made>('POST', `${path}/new-link`));
				window.scrollTo(0, 0);
			} else {
				await api('DELETE', path);
				if (invitation?.id === form.invite.id) invitation = undefined;
			}
			if (confirming === form) confirming = null;
			await load();
		} catch (caught) {
			form.failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});

	const dateOf = (iso: string) =>
		new Date(iso).toLocaleDateString(dateLocale(language.code), {
			day: 'numeric',
			month: 'short',
			year: 'numeric'
		});

	function detail(one: Listed): string {
		if (one.status === 'accepted') {
			return one.accepted_by
				? t('invite_accepted_by', { name: one.accepted_by })
				: t('invite_accepted');
		}
		return t(one.status === 'expired' ? 'invite_expired' : 'invite_expires', {
			date: dateOf(one.expires_at)
		});
	}

	/** The line under the name. An expired or accepted one already says so. */
	const stateOf = (one: Listed) =>
		one.status === 'pending' ? `${t('invite_status.pending')} · ${detail(one)}` : detail(one);

	/** Which invitation a popup is about, the same words as its row. */
	const about = (one: Listed) => ({
		headline: one.name ?? t(`invite_status.${one.status}`),
		sub: one.name ? stateOf(one) : detail(one)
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
		<Field label={t('invite_name')} bind:value={name} maxlength={40} />
		<Field label={t('invite_days')} type="numeric" bind:value={days} />
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		<Button label={t('create_invitation')} onpress={create} />
	{/if}

	<h2>{t('invitations')}</h2>
	<Select
		label={t('invite_filter')}
		options={statuses.map((one) => ({ value: one, label: t(`invite_status.${one}`) }))}
		bind:value={() => status, (value) => ((status = value), load())}
	/>
	{#if listFailure}<Notice kind="error" text={errorText(listFailure)} />{/if}
	{#if invites}
		<ul>
			{#each invites as one (one.id)}
				<li>
					<div class="what">
						{#if one.name}
							<b>{one.name}</b>
							<span class={one.status}>{stateOf(one)}</span>
						{:else}
							<b class={one.status}>{t(`invite_status.${one.status}`)}</b>
							<span>{detail(one)}</span>
						{/if}
					</div>
					{#if one.status !== 'accepted'}
						<div class="act">
							{#if one.status === 'pending'}
								<div>
									<Button
										label={t('new_link')}
										kind="secondary"
										onpress={() => (confirming = { action: 'new_link', invite: one, failure: '' })}
									/>
								</div>
							{/if}
							<div>
								<Button
									label={t('extend')}
									kind="secondary"
									onpress={() => (extending = { invite: one, days: '7', failure: '' })}
								/>
							</div>
							<div>
								<Button
									label={t('revoke')}
									kind="dangerOutline"
									onpress={() => (confirming = { action: 'revoke', invite: one, failure: '' })}
								/>
							</div>
						</div>
					{/if}
				</li>
			{:else}
				<li class="none">{t('no_invitations')}</li>
			{/each}
		</ul>
	{/if}
</div>

{#if extending}
	<Dialog
		title={t('extend_title')}
		{...about(extending.invite)}
		text={t('extend_text')}
		error={extending.failure ? errorText(extending.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (extending = null)}
		confirmLabel={t('extend')}
		onconfirm={extend}
	>
		<Field label={t('extend_days')} type="numeric" bind:value={extending.days} />
	</Dialog>
{/if}

{#if confirming}
	<Dialog
		title={t(`${confirming.action}_title`)}
		{...about(confirming.invite)}
		text={t(`${confirming.action}_text`)}
		error={confirming.failure ? errorText(confirming.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (confirming = null)}
		confirmLabel={t(confirming.action)}
		onconfirm={confirm}
		danger={confirming.action === 'revoke'}
	/>
{/if}

<style>
	.body {
		display: flex;
		flex-direction: column;
		gap: 16px;
		padding: 8px 16px 24px;
	}

	h2 {
		margin: 12px 0 0;
		font-size: 19px;
	}

	ul {
		display: flex;
		flex-direction: column;
		margin: 0;
		padding: 0;
		list-style: none;
		border-top: 1px solid var(--row-border);
	}

	li {
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 10px;
		min-height: 64px;
		padding: 8px 0;
		border-bottom: 1px solid var(--row-border);
	}

	li.none {
		color: var(--muted);
	}

	.what {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	.what span {
		color: var(--muted);
		font-size: 14px;
	}

	.act {
		display: flex;
		gap: 8px;
	}

	.act > div {
		flex: 1;
	}

	.expired,
	.what span.expired {
		color: var(--danger);
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
	}
</style>
