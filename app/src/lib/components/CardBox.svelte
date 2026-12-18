<!-- The white box a card is shown in. One too tall for its place scrolls. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	let { highlight = false, children }: { highlight?: boolean; children: Snippet } = $props();
</script>

<div class:highlight>{@render children()}</div>

<style>
	div {
		display: flex;
		flex-direction: column;
		gap: 14px;
		width: 100%;
		box-sizing: border-box;
		min-height: 0;
		overflow: auto;
		padding: 14px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
	}

	/* The one being looked at, beside another. */
	.highlight {
		border: 2px solid var(--accent);
	}
</style>
