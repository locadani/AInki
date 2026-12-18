import { describe, expect, it } from 'vitest';

import {
	doneEditing,
	earlierMessages,
	latestCard,
	rewound,
	startChat,
	startByHand,
	startEditing,
	withAnswer
} from './chat.ts';

const card = (translation: string) => ({ word: 'ev', translation, explanation: 'Ev büyük.' });
const blank = { word: '', translation: '', explanation: '' };

/** A chat of the card "casa" after one answered message. */
const talked = () => withAnswer(startChat(card('casa')), 'shorter', card('dimora'));

/** `chat` after the card was changed by hand to `to`. */
const edited = (chat: ReturnType<typeof startChat>, to: typeof blank) =>
	doneEditing({ ...startEditing(chat), editing: to });

describe('startChat', () => {
	it('starts with the card, nothing typed and nothing being edited', () => {
		expect(startChat(card('casa'))).toEqual({
			steps: [{ asked: '', card: card('casa') }],
			message: '',
			editing: null
		});
	});
});

describe('editing by hand', () => {
	it('begins with a copy of the latest card', () => {
		const chat = startEditing(talked());
		expect(chat.editing).toEqual(card('dimora'));
		expect(chat.editing).not.toBe(latestCard(chat));
	});

	it('is recorded as a step of its own', () => {
		const chat = edited(talked(), card('abitazione'));
		expect(chat.steps[2]).toEqual({ asked: '', edited: true, card: card('abitazione') });
		expect(chat.editing).toBeNull();
	});

	it('records nothing when nothing changed', () => {
		const chat = edited(talked(), card('dimora'));
		expect(chat.steps).toHaveLength(2);
		expect(chat.editing).toBeNull();
	});

	it('of an empty card written by hand makes it the starting card', () => {
		const chat = startByHand();
		expect(chat.editing).toEqual(blank);
		expect(doneEditing({ ...chat, editing: card('casa') }).steps).toEqual([
			{ asked: '', card: card('casa') }
		]);
	});
});

describe('withAnswer', () => {
	it('adds the message with its card and empties the box', () => {
		const chat = withAnswer(
			{ ...startChat(card('casa')), message: 'shorter' },
			'shorter',
			card('dimora')
		);
		expect(chat.steps[1]).toEqual({ asked: 'shorter', card: card('dimora') });
		expect(chat.message).toBe('');
	});
});

describe('rewound', () => {
	it('drops everything after the step', () => {
		expect(rewound(talked(), 0).steps).toEqual([{ asked: '', card: card('casa') }]);
	});
});

describe('earlierMessages', () => {
	it('are the last ten that were typed', () => {
		let chat = startChat(card('casa'));
		for (let n = 1; n <= 11; n++) chat = withAnswer(chat, `m${n}`, card('casa'));
		// A hand edit is a step without a message.
		chat = edited(chat, card('dimora'));
		expect(earlierMessages(chat)).toEqual(
			['m2', 'm3', 'm4', 'm5', 'm6', 'm7', 'm8', 'm9', 'm10', 'm11']
		);
	});
});
