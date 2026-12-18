<!--
	What an invitation or reset link opens. Its screen shows only while the link
	works; otherwise there is just the message.
-->
<script lang="ts">
	import { onMount, type Snippet } from 'svelte';
	import { ApiError, api } from '#lib/api.ts';
	import { errorText } from '#lib/i18n/index.ts';
	import Failed from './Failed.svelte';

	let {
		kind,
		token,
		children
	}: {
		kind: 'invite' | 'reset';
		token: string;
		/** The screen. It calls `dead` when the server refuses the link. */
		children: Snippet<[dead: () => void, name: string | undefined]>;
	} = $props();

	let status = $state<'checking' | 'alive' | 'dead' | 'failed'>('checking');

	/** Whom an invitation is for, if it says. */
	let name = $state<string>();

	onMount(async () => {
		try {
			const link = await api<{ kind: string; name?: string }>('GET', `/api/links/${encodeURIComponent(token)}`);
			name = link.name;
			status = link.kind === kind ? 'alive' : 'dead';
		} catch (error) {
			status = error instanceof ApiError && error.code === 'dead_link' ? 'dead' : 'failed';
		}
	});
</script>

{#if status === 'alive'}
	{@render children(() => (status = 'dead'), name)}
{:else if status === 'dead'}
	<div role="alert"><b>{errorText('dead_link')}</b></div>
{:else if status === 'failed'}
	<Failed />
{/if}

<style>
	div {
		flex: 1;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		text-align: center;
	}

	b {
		font-size: 22px;
		line-height: 1.4;
	}
</style>
