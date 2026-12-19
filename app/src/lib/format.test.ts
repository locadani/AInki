import { describe, expect, it, vi } from 'vitest';

import { day, dollars, dollarsToMicros, interval, money } from './format';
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

describe('dollarsToMicros', () => {
	it.each([
		['5', 5_000_000],
		['2.50', 2_500_000],
		['.5', 500_000],
		['0.000001', 1],
		[' 3.', 3_000_000]
	])('reads %j as %i millionths', (typed, micros) => {
		expect(dollarsToMicros(typed)).toBe(micros);
	});

	it.each(['', '.', '1.2.3', '-1', '1e3', 'abc', '0.0000001'])('refuses %j', (typed) => {
		expect(dollarsToMicros(typed)).toBeNull();
	});
});

describe('dollars', () => {
	it('shows an amount as a field holds it', () => {
		expect(dollars(1_000_000)).toBe('1.00');
		expect(dollars(2_500_000)).toBe('2.50');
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

describe('day', () => {
	it.each(['Pacific/Auckland', 'Pacific/Honolulu'])('keeps the day in %s', (zone) => {
		vi.stubEnv('TZ', zone);
		expect(day('2027-01-31', 'en')).toBe('31 Jan 2027');
		vi.unstubAllEnvs();
	});
});
