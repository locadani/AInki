<script lang="ts">
	let { text, kind = 'success' }: { text: string; kind?: 'success' | 'error' | 'toast' } = $props();
</script>

<div class={kind} role={kind === 'error' ? 'alert' : 'status'}>{text}</div>

<style>
	div {
		padding: 12px 14px;
		border-radius: 12px;
		font-weight: 700;
	}

	.success {
		background: var(--success);
		color: var(--success-ink);
	}

	.toast {
		background: var(--ink);
		color: #fff;
	}

	/* One line of red text above the button that was tapped. */
	.error {
		padding: 0;
		color: var(--danger);
	}
</style>
