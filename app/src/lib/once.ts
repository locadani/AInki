/** `action` as a button handler that ignores taps made while it still runs. */
export function once<A extends unknown[]>(
	action: (...args: A) => Promise<void>
): (...args: A) => Promise<void> {
	let running = false;
	return async (...args) => {
		if (running) return;
		running = true;
		try {
			await action(...args);
		} finally {
			running = false;
		}
	};
}
