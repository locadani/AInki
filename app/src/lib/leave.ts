/** Leaving a screen for the one it was opened from. */
import { onDestroy } from 'svelte';
import { afterNavigate, goto } from '$app/navigation';

/**
 * For a screen to call as it starts. The function it returns goes to `path`:
 * back to it if the screen was opened from there, so that it is in the history
 * once. Only once, and not if the screen was already left.
 */
export function leaving(): (path: string, replaceState?: boolean) => Promise<void> {
	/** The screen that comes just before this one in the history, if known. */
	let previous: string | undefined;
	afterNavigate((navigation) => {
		// After going back to this screen, `from` is ahead in the history, not behind.
		const ahead = navigation.type === 'popstate' && (navigation.delta ?? 0) < 0;
		previous = ahead ? undefined : navigation.from?.url.pathname;
	});

	let left = false;
	onDestroy(() => (left = true));

	return async (path, replaceState = false) => {
		if (left) return;
		left = true;
		if (previous === path) history.back();
		else await goto(path, { replaceState });
	};
}
