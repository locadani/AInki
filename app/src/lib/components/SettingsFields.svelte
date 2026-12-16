<!-- The AI and study settings of a deck: on its settings screen and when it is made. -->
<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import { DETAILS, LEVELS, type Typed } from '#lib/settings.ts';
	import Field from './Field.svelte';
	import Select from './Select.svelte';
	import SettingRow from './SettingRow.svelte';

	let {
		form = $bindable(),
		tip = $bindable(''),
		choose = false
	}: {
		form: Typed;
		/** The one explanation that shows. */
		tip?: string;
		/** Whether level and detail start with nothing chosen. */
		choose?: boolean;
	} = $props();

	const toggle = (key: string) => (tip = tip === key ? '' : key);
	const none = $derived(choose ? [{ value: '', label: t('choose') }] : []);
	const levels = $derived([...none, ...LEVELS.map((level) => ({ value: level, label: level }))]);
	const details = $derived([
		...none,
		...DETAILS.map((value) => ({ value, label: t(`detail.${value}`) }))
	]);
</script>

<h2>{t('ai_cards')}</h2>
<Select label={t('level')} options={levels} bind:value={form.level} />
<Field
	label={t('focus')}
	tip={t('focus_tip')}
	open={tip === 'focus'}
	ontip={() => toggle('focus')}
	maxlength={200}
	bind:value={form.focus}
/>
<Select label={t('detail')} options={details} bind:value={form.detail} />
<Field
	label={t('ai_note')}
	type="textarea"
	rows={3}
	tip={t('ai_note_tip')}
	open={tip === 'note'}
	ontip={() => toggle('note')}
	maxlength={10000}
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

<style>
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
</style>
