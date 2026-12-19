<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormScreen from '#lib/components/FormScreen.svelte';
	import LinkGate from '#lib/components/LinkGate.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { once } from '#lib/once.ts';
	import { repeatProblem } from '#lib/password.ts';
	import { forget, loadMe } from '#lib/session.svelte.ts';

	const token = $derived(page.params.token ?? '');

	let username = $state('');
	let password = $state('');
	let repeat = $state('');
	let failure = $state('');

	const create = once(async (dead: () => void) => {
		failure = repeatProblem(password, repeat) ?? '';
		if (failure) return;
		try {
			await api('POST', `/api/links/${encodeURIComponent(token)}/invite`, {
				username,
				password,
				app_language: language.code,
				time_zone: Intl.DateTimeFormat().resolvedOptions().timeZone
			});
			// The account is made and logged in: whoever was here before is not.
			forget();
			// A retry would only find the link used. If loading fails, the
			// layout says so at `/`.
			await loadMe().catch(() => {});
			await goto('/');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
			if (failure === 'dead_link') dead();
		}
	});
</script>

<LinkGate kind="invite" {token}>
	{#snippet children(refused, name)}
		<FormScreen title={name ? t('invite_welcome', { name }) : t('invite_title')}>
			<p>{t('invite_intro')}</p>
			<p>{t('invite_no_email')}</p>
			<Field label={t('username')} bind:value={username} autocomplete="username" maxlength={40} />
			<Field
				label={t('password')}
				type="password"
				bind:value={password}
				autocomplete="new-password"
			/>
			<Field
				label={t('repeat_password')}
				type="password"
				bind:value={repeat}
				autocomplete="new-password"
			/>
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<Button label={t('create_account')} onpress={() => create(refused)} />
		</FormScreen>
	{/snippet}
</LinkGate>
