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
	import { once } from '#lib/once.ts';
	import { repeatProblem } from '#lib/password.ts';
	import { loadMe, session } from '#lib/session.svelte.ts';

	const token = $derived(page.params.token ?? '');

	let password = $state('');
	let repeat = $state('');
	let failure = $state('');

	const save = once(async (dead: () => void) => {
		failure = repeatProblem(password, repeat) ?? '';
		if (failure) return;
		try {
			await api('POST', `/api/links/${encodeURIComponent(token)}/reset`, { password });
			// The server has ended the sessions of the link's user, who need not be
			// the one logged in here: ask who still is.
			await loadMe().catch(() => {});
			session.notice = 'password_saved';
			await goto('/login');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
			if (failure === 'dead_link') dead();
		}
	});
</script>

<LinkGate kind="reset" {token}>
	{#snippet children(refused)}
		<FormScreen title={t('reset_title')}>
			<Field
				label={t('new_password')}
				type="password"
				bind:value={password}
				autocomplete="new-password"
			/>
			<Field
				label={t('repeat_new_password')}
				type="password"
				bind:value={repeat}
				autocomplete="new-password"
			/>
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<Button label={t('save_password')} onpress={() => save(refused)} />
		</FormScreen>
	{/snippet}
</LinkGate>
