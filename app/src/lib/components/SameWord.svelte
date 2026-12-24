<!-- A card found with the typed word, small. Pressed, it opens. -->
<script lang="ts">
	import type { Fields } from '#lib/cards.ts';

	let { fields, onpress }: { fields: Fields; onpress: () => void } = $props();
</script>

<button type="button" onclick={() => onpress()}>
	<b>{fields.word} · {fields.translation}</b>
	<span>{fields.explanation}</span>
</button>

<style>
	button {
		display: flex;
		flex: none;
		flex-direction: column;
		gap: 4px;
		width: 100%;
		box-sizing: border-box;
		padding: 12px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
		text-align: left;
		overflow-wrap: anywhere;
	}

	b {
		font-size: 18px;
	}

	span {
		display: -webkit-box;
		overflow: hidden;
		-webkit-box-orient: vertical;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		color: var(--muted);
		font-size: 13px;
		line-height: 1.5;
		white-space: pre-line;
	}
</style>
