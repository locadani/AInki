import { describe, expect, it } from 'vitest';

import { periodLabel, range } from './period.ts';

describe('range', () => {
	it('is the day itself, or one before it', () => {
		expect(range('day', 0, '2026-12-14')).toEqual(['2026-12-14', '2026-12-14']);
		expect(range('day', -1, '2026-12-14')).toEqual(['2026-12-13', '2026-12-13']);
		expect(range('day', -1, '2026-03-01')).toEqual(['2026-02-28', '2026-02-28']);
	});

	it('is the week from Monday to Sunday', () => {
		// 14 December 2026 is a Monday, 20 December a Sunday.
		expect(range('week', 0, '2026-12-14')).toEqual(['2026-12-14', '2026-12-20']);
		expect(range('week', 0, '2026-12-20')).toEqual(['2026-12-14', '2026-12-20']);
		expect(range('week', -1, '2026-12-16')).toEqual(['2026-12-07', '2026-12-13']);
	});

	it('has a week that goes across New Year', () => {
		expect(range('week', 0, '2027-01-01')).toEqual(['2026-12-28', '2027-01-03']);
		expect(range('week', -1, '2027-01-01')).toEqual(['2026-12-21', '2026-12-27']);
		expect(range('week', 1, '2026-12-28')).toEqual(['2027-01-04', '2027-01-10']);
	});

	it('is the month, from its first to its last day', () => {
		expect(range('month', 0, '2026-12-14')).toEqual(['2026-12-01', '2026-12-31']);
		expect(range('month', -1, '2026-12-14')).toEqual(['2026-11-01', '2026-11-30']);
		expect(range('month', -12, '2026-12-14')).toEqual(['2025-12-01', '2025-12-31']);
	});

	it('knows the length of February', () => {
		expect(range('month', -11, '2026-01-15')).toEqual(['2025-02-01', '2025-02-28']);
		expect(range('month', -23, '2026-01-15')).toEqual(['2024-02-01', '2024-02-29']);
	});

	it('is the year', () => {
		expect(range('year', 0, '2026-12-14')).toEqual(['2026-01-01', '2026-12-31']);
		expect(range('year', -1, '2026-01-01')).toEqual(['2025-01-01', '2025-12-31']);
	});
});

describe('periodLabel', () => {
	it('names each kind of period', () => {
		expect(periodLabel('day', 0, '2026-12-14', 'en-GB')).toBe('14 December 2026');
		expect(periodLabel('week', 0, '2027-01-01', 'en-GB')).toBe('28 Dec – 3 Jan 2027');
		expect(periodLabel('month', -1, '2026-12-14', 'en-GB')).toBe('November 2026');
		expect(periodLabel('year', 0, '2026-12-14', 'en-GB')).toBe('2026');
	});
});
