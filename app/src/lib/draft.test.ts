import { afterEach, describe, expect, it, vi } from 'vitest';

import { draft } from './draft';

afterEach(() => {
	vi.restoreAllMocks();
	sessionStorage.clear();
});

describe('draft', () => {
	it('gives back what was saved under a key, until it is cleared', () => {
		draft.save('ada:add', { word: 'ev' });

		expect(draft.load('ada:add')).toEqual({ word: 'ev' });
		expect(draft.load('bob:add')).toBeNull();

		draft.clear('ada:add');
		expect(draft.load('ada:add')).toBeNull();
	});

	it('does without a storage that refuses', () => {
		for (const method of ['setItem', 'getItem', 'removeItem'] as const) {
			vi.spyOn(Storage.prototype, method).mockImplementation(() => {
				throw new DOMException('quota', 'QuotaExceededError');
			});
		}

		expect(() => draft.save('ada:add', 'ev')).not.toThrow();
		expect(draft.load('ada:add')).toBeNull();
		expect(() => draft.clear('ada:add')).not.toThrow();
	});
});
