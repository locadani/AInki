<!-- Instead of SvelteKit's own page, which shows a status and technical text. -->
<script lang="ts">
	import Notice from '#lib/components/Notice.svelte';
	import { errorText } from '#lib/i18n/index.ts';
</script>

<div>
	<Notice kind="error" text={errorText('failed')} />
</div>

<style>
	div {
		flex: 1;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 24px;
		text-align: center;
	}
</style>
