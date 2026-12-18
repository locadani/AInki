<!-- Admin: the fixed part of the AI prompt, to edit here, download and replace. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { ApiError, api, apiText } from '#lib/api.ts';
	import Button from '#lib/components/Button.svelte';
	import Dialog from '#lib/components/Dialog.svelte';
	import Failed from '#lib/components/Failed.svelte';
	import Field from '#lib/components/Field.svelte';
	import Notice from '#lib/components/Notice.svelte';
	import SaveButton from '#lib/components/SaveButton.svelte';
	import ScreenHeader from '#lib/components/ScreenHeader.svelte';
	import { errorText, t } from '#lib/i18n/index.ts';

	/** The prompt in use, once the server has said it. */
	let prompt = $state<string>();
	/** It as it is being edited. */
	let text = $state('');
	/** While a new one is on its way. */
	let sending = $state(false);
	let failed = $state(false);
	let asking = $state(false);
	let failure = $state('');
	let note = $state('');
	let chooser = $state<HTMLInputElement>();
	/** Whether what was sent last is a file, not the text on screen. */
	let uploaded = $state(false);

	async function load() {
		prompt = await apiText('/api/admin/prompt');
		text = prompt;
	}

	onMount(async () => {
		try {
			await load();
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

	// The server's own limit: a larger file or text is refused here, unsent.
	const MAX_BYTES = 65_536;

	/** Puts `body` in the place of the prompt; `done` is said when it is there. */
	async function replace(body: Blob, done: string) {
		if (sending) return;
		note = '';
		failure = '';
		if (body.size > MAX_BYTES) {
			failure = 'bad_prompt_file';
			return;
		}
		sending = true;
		try {
			await api('PUT', '/api/admin/prompt', body);
			await load();
			note = done;
		} catch (caught) {
			failure = caught instanceof ApiError ? caught.code : 'failed';
		} finally {
			sending = false;
		}
	}

	function upload() {
		const file = chooser?.files?.[0];
		if (!file) return;
		uploaded = true;
		replace(file, t('prompt_uploaded'));
	}

	function save() {
		uploaded = false;
		replace(new Blob([text]), t('prompt_saved'));
	}

	/** The server's refusal speaks of a file, which a text typed here is not. */
	const refusal = $derived(
		failure === 'bad_prompt_file' && !uploaded ? t('prompt_refused') : errorText(failure)
	);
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
		<Field
			label={t('current_prompt')}
			hideLabel
			type="textarea"
			rows={18}
			readonly={sending}
			bind:value={text}
		/>
		<SaveButton current={text} saved={prompt} busy={sending} onsave={save} />
		{#if failure}<Notice kind="error" text={refusal} />{/if}
		{#if note && text === prompt}<Notice text={note} />{/if}
		<Button label={t('download_prompt')} kind="secondary" onpress={download} />
		<Button label={t('upload_prompt')} onpress={ask} />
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
</style>
