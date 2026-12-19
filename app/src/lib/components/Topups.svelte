<!-- Admin: a user's top-ups. The ones that can be used show, the others only when asked for. -->
<script module lang="ts">
	/** A top-up as the server sends it: money in millionths of a dollar. */
	export interface Topup {
		id: string;
		amount_micros: number;
		left_micros: number;
		added_at: string;
		last_day: string | null;
		note: string;
		state: 'active' | 'expired' | 'used_up' | 'removed';
	}
</script>

<script lang="ts">
	import { ApiError, api } from '#lib/api.ts';
	import { day, dollarsToMicros, money } from '#lib/format.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { once } from '#lib/once.ts';
	import Button from './Button.svelte';
	import Dialog from './Dialog.svelte';
	import Field from './Field.svelte';

	let {
		userId,
		topups,
		onchange
	}: { userId: string; topups: Topup[]; onchange: () => Promise<void> } = $props();

	let showOld = $state(false);
	/** What the "Add credits" popup holds, while it is open. */
	let adding = $state<{ amount: string; lastDay: string; note: string; failure: string } | null>(
		null
	);
	let removing = $state<{ topup: Topup; failure: string } | null>(null);

	const code = (caught: unknown) => (caught instanceof ApiError ? caught.code : 'failed');
	const active = (topup: Topup) => topup.state === 'active';
	const shown = $derived(showOld ? topups : topups.filter(active));
	const hasOld = $derived(!topups.every(active));
	const dayText = (iso: string) => day(iso, language.code);
	// The day on this phone, written as the server writes days.
	const addedOn = (topup: Topup) => dayText(new Date(topup.added_at).toLocaleDateString('sv'));

	function detail(topup: Topup): string {
		const left = money(topup.left_micros);
		switch (topup.state) {
			case 'removed':
				return t('topup_removed', { amount: money(topup.amount_micros - topup.left_micros) });
			case 'expired':
				return t('topup_expired', { day: dayText(topup.last_day ?? ''), amount: left });
			case 'used_up':
				return t('topup_used_up');
			case 'active':
				return topup.last_day
					? t('topup_left', { amount: left, day: dayText(topup.last_day) })
					: t('topup_left_forever', { amount: left });
		}
	}

	const add = once(async () => {
		const form = adding;
		if (!form) return;
		form.failure = '';
		const micros = dollarsToMicros(form.amount);
		if (!micros) {
			form.failure = 'bad_amount';
			return;
		}
		try {
			await api('POST', `/api/admin/users/${userId}/topups`, {
				micros,
				last_day: form.lastDay || null,
				note: form.note
			});
		} catch (caught) {
			form.failure = code(caught);
			return;
		}
		// Given: from here on, "Add" must not be there to give it twice.
		if (adding === form) adding = null;
		await onchange();
	});

	const remove = once(async () => {
		const form = removing;
		if (!form) return;
		form.failure = '';
		try {
			await api('DELETE', `/api/admin/users/${userId}/topups/${form.topup.id}`);
		} catch (caught) {
			form.failure = code(caught);
			return;
		}
		if (removing === form) removing = null;
		await onchange();
	});

	const removeText = (topup: Topup) => {
		const text = t('remove_topup_text', { amount: money(topup.left_micros) });
		return topup.note ? `${text}\n\n${t('note_shown', { note: topup.note })}` : text;
	};
</script>

{#each shown as topup (topup.id)}
	<div class="topup">
		<div>
			<b>{t('topup_title', { amount: money(topup.amount_micros), day: addedOn(topup) })}</b>
			<span>{detail(topup)}</span>
			{#if topup.note}<i>{topup.note}</i>{/if}
		</div>
		{#if active(topup)}
			<div class="remove">
				<Button
					label={t('remove')}
					kind="dangerOutline"
					onpress={() => (removing = { topup, failure: '' })}
				/>
			</div>
		{/if}
	</div>
{/each}
{#if hasOld}
	<Button
		label={t(showOld ? 'hide_old_topups' : 'show_old_topups')}
		kind="secondary"
		onpress={() => (showOld = !showOld)}
	/>
{/if}
<Button
	label={t('add_credits')}
	onpress={() => (adding = { amount: '', lastDay: '', note: '', failure: '' })}
/>

{#if adding}
	<Dialog
		title={t('add_credits')}
		error={adding.failure ? errorText(adding.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (adding = null)}
		confirmLabel={t('add_confirm')}
		onconfirm={add}
	>
		<Field label={t('amount_dollars')} type="decimal" bind:value={adding.amount} />
		<Field label={t('last_day')} type="date" bind:value={adding.lastDay} />
		<Field
			label={t('topup_note')}
			type="textarea"
			rows={3}
			maxlength={500}
			bind:value={adding.note}
		/>
	</Dialog>
{/if}

{#if removing}
	<Dialog
		title={t('remove_topup_title')}
		text={removeText(removing.topup)}
		error={removing.failure ? errorText(removing.failure) : undefined}
		cancelLabel={t('cancel')}
		oncancel={() => (removing = null)}
		confirmLabel={t('remove')}
		onconfirm={remove}
		danger
	/>
{/if}

<style>
	.topup {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 12px;
	}

	.topup > div:first-child {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
		overflow-wrap: anywhere;
		font-size: 15px;
	}

	span,
	i {
		color: var(--muted);
		font-size: 13px;
	}

	i {
		color: var(--ink);
	}

	.remove {
		flex: none;
		width: 110px;
	}
</style>
