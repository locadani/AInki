<!-- A screen without a header: a title and a form, in the middle. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	let { title, children }: { title: string; children: Snippet } = $props();
</script>

<div>
	<h1>{title}</h1>
	{@render children()}
</div>

<style>
	div {
		flex: 1;
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: 16px;
		padding: 24px;
	}

	h1 {
		margin: 0;
		font-size: 30px;
	}

	/* The explanations between the fields. */
	div > :global(p) {
		margin: 0;
		color: var(--muted);
		font-size: 15px;
		line-height: 1.5;
	}
</style>
