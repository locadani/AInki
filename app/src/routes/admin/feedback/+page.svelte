<!-- Admin: what the users wrote, newest first. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { api } from '#lib/api.ts';
	import Failed from '#lib/components/Failed.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { t } from '#lib/i18n/index.ts';
	import { language } from '#lib/i18n/language.svelte.ts';
	import { dateLocale } from '#lib/period.ts';

	interface Message {
		id: string;
		username: string;
		at: string;
		message: string;
	}

	let messages = $state<Message[]>();
	let failed = $state(false);

	onMount(async () => {
		try {
			messages = await api<Message[]>('GET', '/api/admin/feedback');
		} catch {
			failed = true;
		}
	});

	const when = (at: string) =>
		new Date(at).toLocaleDateString(dateLocale(language.code), { day: 'numeric', month: 'long' });
</script>

<ScreenHeader
	title={t('feedback')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

{#if failed}
	<Failed />
{:else if messages}
	<div class="list">
		{#each messages as item (item.id)}
			<div class="message">
				<div class="head"><b>{item.username}</b><span>{when(item.at)}</span></div>
				<p>{item.message}</p>
			</div>
		{/each}
	</div>
{/if}

<style>
	.list {
		flex: 1;
		border-top: 1px solid var(--row-border);
	}

	.message {
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 12px 16px;
		border-bottom: 1px solid var(--row-border);
		background: #fff;
	}

	.head {
		display: flex;
		justify-content: space-between;
		gap: 12px;
	}

	b {
		font-size: 16px;
	}

	span {
		color: var(--muted);
		font-size: 13px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
</style>
