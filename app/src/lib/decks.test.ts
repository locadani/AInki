import { describe, expect, it } from 'vitest';

import { languageName, path, tree, type Deck, type Node } from './decks';

const deck = (id: string, parent_id: string | null): Deck => ({ id, parent_id, name: id });

// The order of the server: by name, so a deck can come before its parent.
const decks = [
	deck('Food', 'Turkish'),
	deck('German', null),
	deck('Irregular', 'Verbs'),
	deck('Lost', 'gone'),
	deck('Under lost', 'Lost'),
	deck('Turkish', null),
	deck('Verbs', 'Turkish')
];

const shape = (nodes: Node[]): unknown[] => nodes.map((node) => [node.name, shape(node.children)]);

describe('tree', () => {
	it('nests decks at any depth, in the order given, and leaves out orphans', () => {
		expect(shape(tree(decks))).toEqual([
			['German', []],
			[
				'Turkish',
				[
					['Food', []],
					['Verbs', [['Irregular', []]]]
				]
			]
		]);
	});
});

describe('path', () => {
	it('names a deck after the decks it is in', () => {
		expect(path(decks, 'Irregular')).toBe('Turkish › Verbs › Irregular');
		expect(path(decks, 'German')).toBe('German');
	});
});

describe('languageName', () => {
	it('is in the language of the app', () => {
		expect(languageName('tr', 'Turkish', 'it')).toBe('turco');
		expect(languageName('tr', 'Turkish', 'de')).toBe('Türkisch');
	});

	it('is the English name for a code the browser does not know', () => {
		expect(languageName('qq', 'Invented', 'it')).toBe('Invented');
	});
});
