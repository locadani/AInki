<!-- Admin: the fixed part of the AI prompt, to read, download and replace. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api, apiText } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';

	let prompt = $state<string>();
	let failed = $state(false);
	let asking = $state(false);
	let failure = $state('');
	let note = $state('');
	let chooser = $state<HTMLInputElement>();

	onMount(async () => {
		try {
			prompt = await apiText('/api/admin/prompt');
		} catch {
			failed = true;
		}
	});

	function download() {
		if (prompt === undefined) return;
		const link = document.createElement('a');
		link.href = URL.createObjectURL(new Blob([prompt], { type: 'text/plain;charset=utf-8' }));
		link.download = 'prompt.txt';
		link.click();
		URL.revokeObjectURL(link.href);
		failure = '';
		note = t('prompt_downloaded');
	}

	function ask() {
		failure = '';
		note = '';
		asking = true;
	}

	// The browser opens its file chooser only for a tap, so this runs in the tap
	// on "Choose file".
	function choose() {
		asking = false;
		if (!chooser) return;
		chooser.value = '';
		chooser.click();
	}

	let uploading = false;
	// The server's own limit: a larger file is refused here, unsent.
	const MAX_BYTES = 65_536;

	async function upload() {
		const file = chooser?.files?.[0];
		if (!file || uploading) return;
		if (file.size > MAX_BYTES) {
			note = '';
			failure = 'bad_prompt_file';
			return;
		}
		uploading = true;
		try {
			await api('PUT', '/api/admin/prompt', file);
			prompt = await apiText('/api/admin/prompt');
			note = t('prompt_uploaded');
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		} finally {
			uploading = false;
		}
	}
</script>

<ScreenHeader
	title={t('standard_prompt')}
	backLabel={t('back_to_account')}
	onback={() => goto('/account')}
/>

{#if failed}
	<Failed />
{:else if prompt !== undefined}
	<div class="body">
		<p>{t('prompt_text')}</p>
		<!-- A long text that scrolls must be reachable with the keyboard. -->
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div class="current" role="region" aria-label={t('current_prompt')} tabindex="0">
			{prompt}
		</div>
		<Button label={t('download_prompt')} kind="secondary" onpress={download} />
		{#if failure}<Notice kind="error" text={errorText(failure)} />{/if}
		<Button label={t('upload_prompt')} onpress={ask} />
		{#if note}<Notice text={note} />{/if}
	</div>
{/if}

<input type="file" hidden bind:this={chooser} onchange={upload} />

{#if asking}
	<Dialog
		title={t('replace_prompt_title')}
		text={t('replace_prompt_text')}
		cancelLabel={t('cancel')}
		oncancel={() => (asking = false)}
		confirmLabel={t('choose_file')}
		onconfirm={choose}
	/>
{/if}

<style>
	.body {
		flex: 1;
		min-height: 0;
		display: flex;
		flex-direction: column;
		gap: 14px;
		padding: 8px 16px 24px;
	}

	p {
		margin: 0;
		font-size: 15px;
		line-height: 1.5;
	}

	.current {
		flex: 1;
		min-height: 160px;
		max-height: 50dvh;
		overflow: auto;
		padding: 14px 16px;
		border: 1px solid #dde2ea;
		border-radius: 16px;
		background: #fff;
		font-size: 14px;
		line-height: 1.5;
		white-space: pre-wrap;
		overflow-wrap: break-word;
	}
</style>
