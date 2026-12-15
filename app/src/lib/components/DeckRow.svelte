<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Icon from './Icon.svelte';

	let {
		name,
		level,
		hasChildren,
		expanded,
		counts,
		ontoggle,
		onopen,
		onadd
	}: {
		name: string;
		/** How many decks this one is inside. */
		level: number;
		hasChildren: boolean;
		expanded: boolean;
		counts: { new: number; learn: number; due: number };
		ontoggle: () => void;
		onopen: () => void;
		/** Without it, the row has no "+ add". */
		onadd?: () => void;
	} = $props();

	const kinds = ['new', 'learn', 'due'] as const;
</script>

<div class="row">
	<div class="chevron" style:margin-left="{24 * level}px">
		{#if hasChildren}
			<button
				type="button"
				aria-expanded={expanded}
				aria-label={t('show_inside', { name })}
				onclick={() => ontoggle()}
			>
				<Icon name={expanded ? 'chevron-down' : 'chevron-right'} size={20} />
			</button>
		{/if}
	</div>
	<button type="button" class="open" onclick={() => onopen()}>
		<b class="name">{name}</b>
		{#each kinds as kind}
			<span class="count">
				<b class={kind}>{counts[kind]}</b>
				<span class="caption">{t(kind)}</span>
			</span>
		{/each}
	</button>
	{#if onadd}
		<button
			type="button"
			class="add"
			aria-label={t('add_with_ai', { name })}
			onclick={() => onadd()}
		>
			<span class="plus"><Icon name="plus" /></span>
			<span class="caption">{t('add')}</span>
		</button>
	{/if}
</div>

<style>
	.row {
		display: flex;
		align-items: center;
		gap: 4px;
		padding-right: 12px;
		border-bottom: 1px solid var(--row-border);
		background: #fff;
	}

	button {
		background: transparent;
		padding: 0;
	}

	.chevron {
		flex: none;
		display: flex;
		justify-content: center;
		width: 44px;
	}

	.chevron button {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 56px;
		color: var(--muted);
	}

	.chevron :global(svg) {
		stroke-width: 2.4;
	}

	.open {
		flex: 1;
		display: flex;
		align-items: center;
		gap: 4px;
		min-width: 0;
		min-height: 84px;
		padding: 12px 0;
		text-align: left;
	}

	.name {
		flex: 1;
		min-width: 0;
		overflow-wrap: anywhere;
		font-size: 19px;
	}

	.count,
	.add {
		display: flex;
		flex-direction: column;
		align-items: center;
		min-width: 40px;
	}

	.count b,
	.plus {
		height: 24px;
		line-height: 24px;
		font-size: 19px;
	}

	.new {
		color: var(--count-new);
	}

	.learn {
		color: var(--count-learn);
	}

	.due {
		color: var(--count-due);
	}

	.caption {
		color: var(--muted);
		font-size: 12px;
		line-height: 16px;
	}

	.add {
		flex: none;
		justify-content: center;
		min-height: 56px;
	}

	.plus {
		display: flex;
		align-items: center;
		color: var(--add);
	}

	.plus :global(svg) {
		stroke-width: 2.8;
	}
</style>
