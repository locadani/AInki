<!-- A screen that could not be shown. -->
<script lang="ts">
	import { errorText } from '#lib/i18n/index.ts';
	import Notice from './Notice.svelte';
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
