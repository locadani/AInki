import { describe, expect, it } from 'vitest';

import { interval, money } from './format';
import { t } from './i18n/index.ts';

describe('money', () => {
	it.each([
		[0, '$0.00'],
		[1_000_000, '$1.00'],
		[50_000, '$0.05'],
		[1_234_567, '$1.23'],
		[5_000, '$0.01']
	])('shows %i millionths of a dollar as %s', (micros, shown) => {
		expect(money(micros)).toBe(shown);
	});
});

describe('interval', () => {
	const DAY = 24 * 60 * 60;

	it.each([
		[60, '1 min'],
		[330, '6 min'],
		[600, '10 min'],
		[DAY, '1 day'],
		[4 * DAY, '4 days'],
		[30 * DAY, '1 month'],
		[60 * DAY, '2 months'],
		[364 * DAY, '1 year'],
		[365 * DAY, '1 year'],
		[3 * 365 * DAY, '3 years']
	])('says %i seconds as %s', (seconds, said) => {
		expect(interval(seconds, t)).toBe(said);
	});
});
