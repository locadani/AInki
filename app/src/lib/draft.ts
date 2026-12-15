/**
 * What a screen has not saved yet, kept in this tab, so that a reload or an
 * ended session does not lose it. A key names the user and the screen. A browser
 * that refuses the storage only loses this safety net.
 */
const stored = (key: string) => `draft:${key}`;

export const draft = {
	save(key: string, value: unknown): void {
		try {
			sessionStorage.setItem(stored(key), JSON.stringify(value));
		} catch {
			// Full or forbidden.
		}
	},

	/** What was saved under `key`, or `null`. */
	load<T>(key: string): T | null {
		try {
			return JSON.parse(sessionStorage.getItem(stored(key)) ?? 'null');
		} catch {
			return null;
		}
	},

	clear(key: string): void {
		try {
			sessionStorage.removeItem(stored(key));
		} catch {
			// Forbidden: nothing was saved either.
		}
	}
};
