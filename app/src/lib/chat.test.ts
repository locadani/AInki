import { describe, expect, it } from 'vitest';

import { earlierMessages, openChat, rewound, withAnswer } from './chat.ts';

const card = (translation: string) => ({ word: 'ev', translation, explanation: 'Ev büyük.' });

/** A chat of the card "casa" after one answered message. */
const talked = () => withAnswer(openChat(null, card('casa')), 'shorter', card('dimora'));

describe('openChat', () => {
	it('starts with the card as it is', () => {
		expect(openChat(null, card('casa'))).toEqual({
			steps: [{ asked: '', card: card('casa') }],
			left: card('casa'),
			message: ''
		});
	});

	it('keeps the chat of a card that was not touched', () => {
		// Left with "Back": the card is still "casa", the chat is at "dimora".
		const chat = talked();
		expect(openChat(chat, card('casa'))).toEqual(chat);
	});

	it('adds a card edited by hand since the chat was left', () => {
		const chat = openChat(talked(), card('abitazione'));
		expect(chat.steps.map((step) => step.card.translation)).toEqual([
			'casa',
			'dimora',
			'abitazione'
		]);
		expect(chat.left).toEqual(card('abitazione'));
	});

	it('does not add a card edited to what the chat already shows', () => {
		expect(openChat(talked(), card('dimora')).steps).toHaveLength(2);
	});
});

describe('withAnswer', () => {
	it('adds the message with its card and empties the box', () => {
		const chat = withAnswer(
			{ ...openChat(null, card('casa')), message: 'shorter' },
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
		let chat = openChat(null, card('casa'));
		for (let n = 1; n <= 11; n++) chat = withAnswer(chat, `m${n}`, card('casa'));
		// A hand edit is a step without a message.
		chat = openChat(chat, card('dimora'));
		expect(earlierMessages(chat)).toEqual(
			['m2', 'm3', 'm4', 'm5', 'm6', 'm7', 'm8', 'm9', 'm10', 'm11']
		);
	});
});
