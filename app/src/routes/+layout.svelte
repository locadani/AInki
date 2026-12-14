<script lang="ts">
	import '@fontsource/atkinson-hyperlegible-next/400.css';
	import '@fontsource/atkinson-hyperlegible-next/500.css';
	import '@fontsource/atkinson-hyperlegible-next/700.css';
	import '../app.css';

	let { children } = $props();
</script>

<main class="column">
	{@render children()}
</main>
