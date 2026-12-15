<!-- The popup for a reached AI limit: what was used and what is left. -->
<script module lang="ts">
	/** What the server sends with `ai_limit`: money in millionths of a dollar. */
	export interface LimitStatus {
		used_today: number;
		left_today: number;
		used_month: number;
		left_month: number;
		/** The limit that is reached. */
		period: 'day' | 'month';
	}
</script>

<script lang="ts">
	import { money } from '#lib/format.ts';
	import { t } from '#lib/i18n/index.ts';
	import Dialog from './Dialog.svelte';

	let { status, onclose }: { status: LimitStatus; onclose: () => void } = $props();

	const amounts = ['used_today', 'left_today', 'used_month', 'left_month'] as const;
</script>

<Dialog
	title={t(`limit_${status.period}_title`)}
	text={t(`limit_${status.period}_text`)}
	rows={amounts.map((key) => ({ label: t(key), value: money(status[key]) }))}
	confirmLabel={t('ok')}
	onconfirm={onclose}
/>
