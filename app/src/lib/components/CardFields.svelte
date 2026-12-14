<!-- The three fields of a card, to read or to type in. The screen lays them out. -->
<script lang="ts">
	import type { Fields } from '#lib/cards.ts';
	import { t } from '#lib/i18n/index.ts';
	import Field from './Field.svelte';

	let {
		fields = $bindable(),
		editing,
		readonly = false,
		rows = 7
	}: {
		fields: Fields;
		editing: boolean;
		/** The boxes show the text but take no typing. */
		readonly?: boolean;
		/** How tall the box of the explanation is. */
		rows?: number;
	} = $props();

	/** As many as the server takes. */
	const MAX = 10_000;
</script>

{#if editing}
	<Field
		label={t('word')}
		maxlength={MAX}
		autocomplete="off"
		{readonly}
		bind:value={fields.word}
	/>
	<Field
		label={t('translation')}
		maxlength={MAX}
		autocomplete="off"
		{readonly}
		bind:value={fields.translation}
	/>
	<Field
		label={t('explanation')}
		type="textarea"
		{rows}
		maxlength={MAX}
		{readonly}
		bind:value={fields.explanation}
	/>
{:else}
	<div>
		<div class="label">{t('word')}</div>
		<div class="big">{fields.word}</div>
	</div>
	<div>
		<div class="label">{t('translation')}</div>
		<div class="big">{fields.translation}</div>
	</div>
	<div>
		<div class="label">{t('explanation')}</div>
		<div class="long">{fields.explanation}</div>
	</div>
{/if}

<style>
	div {
		overflow-wrap: anywhere;
	}

	.label {
		color: var(--muted);
		font-size: 13px;
	}

	.big {
		font-size: 24px;
		font-weight: 700;
	}

	.long {
		font-size: 15px;
		line-height: 1.5;
		white-space: pre-line;
	}
</style>
