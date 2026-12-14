import { describe, expect, it } from 'vitest';

import { money } from './format';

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
