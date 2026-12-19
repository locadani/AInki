<script lang="ts">
	import { goto } from '$app/navigation';
	import { ApiError, api } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import CreditsBox from '#lib/components/CreditsBox.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Field from '#lib/components/Field.svelte';
	import Icon from '#lib/components/Icon.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import Select from '#lib/components/Select.svelte';
	import { draft } from '#lib/draft.ts';
	import { errorText, setLanguage, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';
	import { repeatProblem } from '#lib/password.ts';
	import { forget, session, type Me } from '#lib/session.svelte.ts';

	const hours = Array.from({ length: 24 }, (_, hour) => ({
		value: String(hour),
		label: `${String(hour).padStart(2, '0')}:00`
	}));
	const languages = $derived(
		['en', 'it', 'de', 'tr'].map((code) => ({ value: code, label: t(`language.${code}`) }))
	);

	// The layout shows this screen only to somebody logged in.
	const me = session.me as Me;
	const saved = { day: String(me.day_start_hour), language: me.app_language };
	let day = $state(saved.day);
	let appLanguage = $state(saved.language);

	let tipOpen = $state(false);
	let saveFailure = $state('');
	let logOutFailure = $state('');
	let passwordChanged = $state(false);
	/** What the "Change password" popup holds, while it is open. */
	let change = $state<{ current: string; next: string; repeat: string; failure: string } | null>(
		null
	);

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');

	const save = once(async () => {
		saveFailure = '';
		const changes = { day_start_hour: Number(day), app_language: appLanguage };
		try {
			await api('PATCH', '/api/me', changes);
			session.me = { ...me, ...changes };
			setLanguage(changes.app_language);
			await goto('/');
		} catch (caught) {
			saveFailure = code(caught);
		}
	});

	// What was typed outlives an ended session, until sent or cancelled.
	const feedbackKey = `${me.id}:feedback`;
	let feedbackSent = $state(false);
	/** What the "Send feedback" popup holds, while it is open. */
	let feedback = $state<{ message: string; failure: string } | null>(null);

	const sendFeedback = once(async () => {
		const form = feedback;
		if (!form) return;
		form.failure = '';
		try {
			await api('POST', '/api/feedback', { message: form.message });
			draft.clear(feedbackKey);
			if (feedback === form) feedback = null;
			feedbackSent = true;
		} catch (caught) {
			form.failure = code(caught);
		}
	});

	function askFeedback() {
		passwordChanged = false;
		feedbackSent = false;
		feedback = { message: draft.load<string>(feedbackKey) ?? '', failure: '' };
	}

	function cancelFeedback() {
		draft.clear(feedbackKey);
		feedback = null;
	}

	$effect(() => {
		if (!feedback) return;
		if (feedback.message) draft.save(feedbackKey, feedback.message);
		else draft.clear(feedbackKey);
	});

	function askPassword() {
		passwordChanged = false;
		feedbackSent = false;
		change = { current: '', next: '', repeat: '', failure: '' };
	}

	const changePassword = once(async () => {
		const form = change;
		if (!form) return;
		form.failure = repeatProblem(form.next, form.repeat) ?? '';
		if (form.failure) return;
		try {
			await api('POST', '/api/me/password', { current: form.current, new: form.next });
			// Not after "Cancel", which leaves the screen as it was.
			if (change === form) change = null;
			passwordChanged = true;
		} catch (caught) {
			form.failure = code(caught);
		}
	});

	const logOut = once(async () => {
		logOutFailure = '';
		try {
			await api('POST', '/api/logout');
			// The layout then leads to "Log in".
			forget();
		} catch (caught) {
			logOutFailure = code(caught);
		}
	});
</script>

<ScreenHeader title={t('account')} backLabel={t('back_to_decks')} onback={() => goto('/')} />

<div class="settings">
	<CreditsBox />
	<div class="day">
		<span>
			{t('day_start')}
			<button
				type="button"
				aria-label={t('what_is', { name: t('day_start') })}
				onclick={() => (tipOpen = !tipOpen)}
			>
				<Icon name="info" size={18} />
			</button>
		</span>
		<Select label={t('day_start')} hideLabel options={hours} bind:value={day} />
		{#if tipOpen}<div class="tip" role="tooltip">{t('day_start_tip')}</div>{/if}
	</div>
	<Select label={t('app_language')} options={languages} bind:value={appLanguage} />
	<Button label={t('change_password')} kind="row" onpress={askPassword} />
	{#if logOutFailure}<Notice kind="error" text={errorText(logOutFailure)} />{/if}
	<Button label={t('send_feedback')} kind="row" onpress={askFeedback} />
	<Button label={t('log_out')} kind="dangerRow" onpress={logOut} />
	{#if me.is_admin}
		<h2>{t('admin')}</h2>
		<Button label={t('users')} kind="row" onpress={() => goto('/admin/users')} />
		<Button label={t('invite_user')} kind="row" onpress={() => goto('/admin/invite')} />
		<Button label={t('standard_prompt')} kind="row" onpress={() => goto('/admin/prompt')} />
		<Button
			label={t('language_instructions')}
			kind="row"
			onpress={() => goto('/admin/languages')}
		/>
		<Button label={t('default_limit')} kind="row" onpress={() => goto('/admin/limit')} />
		<Button label={t('feedback')} kind="row" onpress={() => goto('/admin/feedback')} />
	{/if}
	{#if passwordChanged}<Notice text={t('password_changed')} />{/if}
	{#if feedbackSent}<Notice text={t('feedback_sent')} />{/if}
</div>

<div class="bottom">
	{#if saveFailure}<Notice kind="error" text={errorText(saveFailure)} />{/if}
	<SaveButton current={{ day, language: appLanguage }} {saved} onsave={save} />
</div>

{#if tipOpen}
	<button
		type="button"
		class="elsewhere"
		aria-label={t('close_explanation')}
		onclick={() => (tipOpen = false)}
	></button>
{/if}

{#if feedback}
	<Dialog
		title={t('send_feedback')}
		error={feedback.failure ? errorText(feedback.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={cancelFeedback}
		confirmLabel={t('send')}
		onconfirm={sendFeedback}
	>
		<Field
			label={t('your_message')}
			hideLabel
			type="textarea"
			rows={5}
			maxlength={5000}
			placeholder={t('feedback_placeholder')}
			bind:value={feedback.message}
		/>
	</Dialog>
{/if}

{#if change}
	<Dialog
		title={t('change_password')}
		error={change.failure ? errorText(change.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (change = null)}
		confirmLabel={t('change')}
		onconfirm={changePassword}
	>
		<Field
			label={t('current_password')}
			type="password"
			bind:value={change.current}
			autocomplete="current-password"
		/>
		<Field
			label={t('new_password')}
			type="password"
			bind:value={change.next}
			autocomplete="new-password"
		/>
		<Field
			label={t('repeat_new_password')}
			type="password"
			bind:value={change.repeat}
			autocomplete="new-password"
		/>
	</Dialog>
{/if}

<style>
	.settings {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 8px 16px;
	}

	h2 {
		margin: 8px 0 0;
		font-size: 19px;
	}

	.day {
		position: relative;
		display: flex;
		flex-direction: column;
		gap: 2px;
		font-size: 15px;
		font-weight: 700;
	}

	.day span {
		display: flex;
		align-items: center;
	}

	/* Above the "tap elsewhere to close" layer. */
	.day button {
		position: relative;
		z-index: 2;
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		margin-left: -6px;
		background: transparent;
		color: var(--muted);
	}

	.tip {
		position: absolute;
		top: 44px;
		right: 0;
		left: 0;
		z-index: 3;
		padding: 10px 12px;
		border-radius: 10px;
		background: var(--ink);
		color: #fff;
		font-size: 13px;
		font-weight: 400;
		line-height: 1.45;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
	}

	.elsewhere {
		position: fixed;
		inset: 0;
		z-index: 1;
		background: transparent;
	}
</style>
