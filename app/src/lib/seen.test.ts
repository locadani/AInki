import { afterEach, describe, expect, it } from 'vitest';

import { setLanguage } from '#lib/i18n/index.ts';

import { seen } from './seen.ts';

afterEach(() => setLanguage('en'));

describe('seen', () => {
	const now = new Date(2026, 11, 14, 9, 30);

	it('says when somebody last used the app', () => {
		expect(seen(new Date(2026, 11, 14, 1, 0).toISOString(), now)).toBe('Used today');
		expect(seen(new Date(2026, 11, 13, 23, 59).toISOString(), now)).toBe('Used yesterday');
		expect(seen(new Date(2026, 11, 8, 12, 0).toISOString(), now)).toBe('Last used 8 December');
		expect(seen(new Date(2025, 10, 2, 12, 0).toISOString(), now)).toBe('Last used 2 November 2025');
	});

	it('knows somebody who never did', () => {
		expect(seen(null, now)).toBe('Never used');
	});

	it('follows the language', () => {
		setLanguage('it');
		expect(seen(null, now)).toBe('Mai usato');
	});
});
