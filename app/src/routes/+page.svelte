<!-- The decks. So far only the header, with the way to the account. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import Icon from '#lib/components/Icon.svelte';
	import { t } from '#lib/i18n/index.ts';
</script>

<header>
	<h1>{t('decks')}</h1>
	<button type="button" aria-label={t('account')} onclick={() => goto('/account')}>
		<Icon name="circle-user" size={26} />
	</button>
</header>

<style>
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 22px 16px 12px;
		border-bottom: 1px solid var(--row-border);
	}

	h1 {
		margin: 0;
		font-size: 28px;
	}

	button {
		display: flex;
		align-items: center;
		justify-content: center;
		width: 44px;
		height: 44px;
		border-radius: 12px;
		background: transparent;
	}
</style>
