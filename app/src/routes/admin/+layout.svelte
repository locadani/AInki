<!-- The admin screens, for the admin only. Anybody else gets what an unknown page gets. -->
<script lang="ts">
	import Failed from '#lib/components/Failed.svelte';
	import { session } from '#lib/session.svelte.ts';

	let { children } = $props();
</script>

{#if session.me?.is_admin}
	{@render children()}
{:else}
	<Failed />
{/if}
