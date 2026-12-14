<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { ApiError, api } from '#lib/api.ts';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import Select from '#lib/components/Select.svelte';
	import SettingRow from '#lib/components/SettingRow.svelte';
	import type { Deck } from '#lib/decks.ts';
	import { errorText, t } from '#lib/i18n/index.ts';
	import { once } from '#lib/once.ts';

	/** What `GET /api/decks/{id}/settings` answers and `PUT` takes. */
	interface Settings {
		new_per_day: number;
		reviews_per_day: number;
		retention_percent: number;
		learning_steps: number[];
		relearning_step: number;
		max_interval_years: number;
		level: string;
		focus: string;
		detail: string;
		ai_note: string;
	}

	const id = page.params.id as string;
	const url = `/api/decks/${encodeURIComponent(id)}`;
	const back = () => goto(`/decks/${id}`);

	const levels = ['A1', 'A2', 'B1', 'B2', 'C1', 'C2'].map((level) => ({
		value: level,
		label: level
	}));
	const details = $derived(
		['short', 'normal', 'detailed'].map((value) => ({ value, label: t(`detail.${value}`) }))
	);

	/** The settings as they are typed. */
	function asTyped(settings: Settings) {
		return {
			level: settings.level,
			focus: settings.focus,
			detail: settings.detail,
			note: settings.ai_note,
			newPerDay: String(settings.new_per_day),
			reviews: String(settings.reviews_per_day),
			retention: String(settings.retention_percent),
			steps: settings.learning_steps.join(', '),
			relearn: String(settings.relearning_step),
			longest: String(settings.max_interval_years)
		};
	}

	/** The whole number typed, or nothing. The server pulls it into its range. */
	function number(typed: string): number | undefined {
		const value = Math.trunc(Number(typed.trim().replace(',', '.')));
		if (!typed.trim() || Number.isNaN(value)) return undefined;
		return Math.max(-Number.MAX_SAFE_INTEGER, Math.min(value, Number.MAX_SAFE_INTEGER));
	}

	let name = $state('');
	let saved = $state<ReturnType<typeof asTyped>>();
	let form = $state<ReturnType<typeof asTyped>>();
	let failed = $state(false);
	let failure = $state('');
	/** The one explanation that shows. */
	let tip = $state('');

	const toggle = (key: string) => (tip = tip === key ? '' : key);

	onMount(async () => {
		try {
			const [deck, settings] = await Promise.all([
				api<Deck>('GET', url),
				api<Settings>('GET', `${url}/settings`)
			]);
			name = deck.name;
			saved = asTyped(settings);
			form = asTyped(settings);
		} catch {
			failed = true;
		}
	});

	const save = once(async () => {
		if (!form) return;
		failure = '';
		const numbers = {
			new_per_day: number(form.newPerDay),
			reviews_per_day: number(form.reviews),
			retention_percent: number(form.retention),
			relearning_step: number(form.relearn),
			max_interval_years: number(form.longest)
		};
		const steps = form.steps
			.split(/[\s,]+/)
			.filter(Boolean)
			.map(number);
		if (!steps.length || [...Object.values(numbers), ...steps].includes(undefined)) {
			failure = 'empty_fields';
			return;
		}
		try {
			await api('PUT', `${url}/settings`, {
				...numbers,
				learning_steps: steps,
				level: form.level,
				focus: form.focus,
				detail: form.detail,
				ai_note: form.note
			});
			await back();
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		}
	});
</script>

{#if failed}
	<Failed />
{:else if form}
	<div class="screen">
		<ScreenHeader
			title={t('settings_title', { name })}
			backLabel={t('back_to_deck')}
			onback={back}
		/>

		<div class="settings">
			<h2>{t('ai_cards')}</h2>
			<Select label={t('level')} options={levels} bind:value={form.level} />
			<Field label={t('focus')} maxlength={200} bind:value={form.focus} />
			<Select label={t('detail')} options={details} bind:value={form.detail} />
			<Field
				label={t('ai_note')}
				type="textarea"
				rows={3}
				maxlength={200}
				hint={t('ai_note_count', { count: form.note.length })}
				bind:value={form.note}
			/>

			<h2 class="study">{t('study_settings')}</h2>
			<SettingRow
				label={t('new_per_day')}
				tip={t('new_per_day_tip')}
				open={tip === 'newPerDay'}
				ontip={() => toggle('newPerDay')}
				bind:value={form.newPerDay}
			/>
			<SettingRow
				label={t('reviews_per_day')}
				tip={t('reviews_per_day_tip')}
				open={tip === 'reviews'}
				ontip={() => toggle('reviews')}
				bind:value={form.reviews}
			/>
			<details>
				<summary>{t('additional_settings')}</summary>
				<div>
					<SettingRow
						label={t('retention')}
						tip={t('retention_tip')}
						open={tip === 'retention'}
						ontip={() => toggle('retention')}
						bind:value={form.retention}
					/>
					<SettingRow
						label={t('steps')}
						tip={t('steps_tip')}
						inputmode="text"
						open={tip === 'steps'}
						ontip={() => toggle('steps')}
						bind:value={form.steps}
					/>
					<SettingRow
						label={t('relearn')}
						tip={t('relearn_tip')}
						open={tip === 'relearn'}
						ontip={() => toggle('relearn')}
						bind:value={form.relearn}
					/>
					<SettingRow
						label={t('longest')}
						tip={t('longest_tip')}
						open={tip === 'longest'}
						ontip={() => toggle('longest')}
						bind:value={form.longest}
					/>
				</div>
			</details>
		</div>

		<div class="bottom">
			{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
			<SaveButton current={form} {saved} onsave={save} />
		</div>
	</div>

	{#if tip}
		<button
			type="button"
			class="elsewhere"
			aria-label={t('close_explanation')}
			onclick={() => (tip = '')}
		></button>
	{/if}
{/if}

<style>
	/* The settings scroll, and "Save" stays in sight. */
	.screen {
		display: flex;
		flex-direction: column;
		height: 100dvh;
	}

	.settings {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 14px;
		min-height: 0;
		overflow: auto;
		padding: 4px 16px 20px;
	}

	/* A column that scrolls would otherwise squeeze what is in it. */
	.settings > :global(*) {
		flex-shrink: 0;
	}

	h2 {
		margin: 0;
		font-size: 19px;
	}

	.study {
		margin-top: 12px;
	}

	details {
		border-top: 1px solid var(--row-border);
	}

	summary {
		min-height: 48px;
		font-size: 15px;
		font-weight: 700;
		line-height: 48px;
		cursor: pointer;
	}

	details > div {
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding-top: 4px;
	}

	.bottom {
		display: flex;
		flex-direction: column;
		gap: 10px;
		padding: 12px 16px 24px;
		border-top: 1px solid var(--row-border);
	}

	.elsewhere {
		position: fixed;
		inset: 0;
		z-index: 1;
		background: transparent;
	}
</style>
