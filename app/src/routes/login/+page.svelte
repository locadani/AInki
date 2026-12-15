<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Field from '#lib/components/Field.svelte';
	import FormScreen from '#lib/components/FormScreen.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { loadMe, session } from '#lib/session.svelte.ts';

	let username = $state('');
	let password = $state('');
	/** The code of what the last try ran into. */
	let failure = $state('');

	const error = $derived(failure || (session.notice === 'ended' ? 'not_logged_in' : ''));

	const logIn = once(async () => {
		failure = '';
		try {
			const time_zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
			await api('POST', '/api/login', { username, password, time_zone });
			await loadMe();
			await goto('/');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});
</script>

<FormScreen title={t('log_in')}>
	{#if session.notice === 'password_saved'}
		<Notice text={t('password_saved')} />
	{/if}
	<Field label={t('username')} bind:value={username} autocomplete="username" />
	<Field
		label={t('password')}
		type="password"
		bind:value={password}
		autocomplete="current-password"
	/>
	{#if error}<Notice kind="error" text={errorText(error)} />{/if}
	<Button label={t('log_in')} onpress={logIn} />
	<p>{t('forgot_password')}</p>
</FormScreen>
