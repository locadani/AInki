<script lang="ts">
	import { t } from '#lib/i18n/index.ts';
	import Button from './Button.svelte';

	let {
		current,
		saved,
		onsave,
		label,
		icon = false
	}: {
		/** What is on screen. */
		current: unknown;
		/** What the server has. */
		saved: unknown;
		onsave: () => void;
		label?: string;
		icon?: boolean;
	} = $props();

	// The one rule for every Save button: active only when something changed.
	const unchanged = $derived(JSON.stringify(current) === JSON.stringify(saved));
</script>

<Button
	label={label ?? t('save')}
	icon={icon ? 'save' : undefined}
	disabled={unchanged}
	onpress={onsave}
/>
