<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Button from './Button.svelte';

	let { url, note }: { url: string; note?: string } = $props();

	let copiedUrl = $state<string>();

	async function copy() {
		try {
			await navigator.clipboard.writeText(url);
			copiedUrl = url;
		} catch {
			// Refused, or not on HTTPS: the link stays on screen to copy by hand.
		}
	}

	async function send() {
		try {
			await navigator.share({ url });
		} catch {
			// Closed without sending, or the browser cannot share.
		}
	}
</script>

<div class="share">
	<div class="url">{url}</div>
	{#if note}<p>{note}</p>{/if}
	<div class="buttons">
		<div>
			<Button
				label={copiedUrl === url ? t('copied') : t('copy_link')}
				kind="secondary"
				onpress={copy}
			/>
		</div>
		<div><Button label={t('send')} onpress={send} /></div>
	</div>
</div>

<style>
	.share {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}

	.url {
		padding: 12px 14px;
		border: 1.5px solid var(--border);
		border-radius: 12px;
		background: #fff;
		font-size: 15px;
		word-break: break-all;
	}

	p {
		margin: 0;
		color: var(--muted);
		font-size: 15px;
		text-align: center;
	}

	.buttons {
		display: flex;
		gap: 8px;
	}

	.buttons > div {
		flex: 1;
	}
</style>
