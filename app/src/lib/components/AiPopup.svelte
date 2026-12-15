<!-- The two answers of the AI that get a popup rather than a line of text. -->
<script module lang="ts">
	import { ApiError } from '#lib/api.ts';

	/** Whether `caught` is one of them. */
	export const hasPopup = (caught: unknown): caught is ApiError =>
		caught instanceof ApiError && ['ai_limit', 'word_problem'].includes(caught.code);
</script>

<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Dialog from './Dialog.svelte';
	import LimitDialog from './LimitDialog.svelte';

	let { problem, onclose }: { problem: ApiError; onclose: () => void } = $props();
</script>

{#if problem.code === 'ai_limit'}
	<LimitDialog status={problem.data} {onclose} />
{:else}
	<Dialog
		title={t('word_problem_title')}
		text={t('word_problem_text', { heard: problem.data.heard })}
		confirmLabel={t('ok')}
		onconfirm={onclose}
	/>
{/if}
