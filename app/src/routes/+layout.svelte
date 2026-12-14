<script lang="ts">
	import '@fontsource/atkinson-hyperlegible-next/400.css';
	import '@fontsource/atkinson-hyperlegible-next/500.css';
	import '@fontsource/atkinson-hyperlegible-next/700.css';
	import '../app.css';

	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Failed from '#lib/components/Failed.svelte';
	import { loadMe, session } from '#lib/session.svelte.ts';

	let { children } = $props();

	/** The screens for who is not logged in. */
	const open: (string | null)[] = ['/login', '/invite/[token]', '/reset/[token]'];
	const isOpen = $derived(open.includes(page.route.id));

	// Nothing shows until the server has said who this is.
	let started = $state(false);

	onMount(async () => {
		// What went wrong is in `session`.
		await loadMe().catch(() => {});
		started = true;
	});

	$effect(() => {
		if (started && !isOpen && !session.me && !session.failed) {
			goto('/login', { replace: true });
		}
	});
</script>

<main class="column">
	{#if started}
		{#if isOpen || session.me}
			{@render children()}
		{:else if session.failed}
			<Failed />
		{/if}
	{/if}
</main>
