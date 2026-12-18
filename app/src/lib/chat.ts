/** The chat that changes one card: what was asked, and the card after each message.
 * The screen holds it, so that its draft keeps it. */
import type { Fields } from './cards.ts';

export interface Step {
	/** Empty for the card the chat started with, and for a change made by hand. */
	asked: string;
	card: Fields;
}

export interface Chat {
	/** Never empty: the last one is the card as the chat has it. */
	steps: Step[];
	/** The screen's card when the chat was last left, to notice a change by hand. */
	left: Fields;
	/** What is typed and not yet answered. */
	message: string;
}

/** As many earlier messages as the server takes. */
const MAX_EARLIER = 10;

const copy = ({ word, translation, explanation }: Fields): Fields => ({
	word,
	translation,
	explanation
});

export const sameFields = (a: Fields, b: Fields) =>
	a.word === b.word && a.translation === b.translation && a.explanation === b.explanation;

export const latestCard = (chat: Chat): Fields => chat.steps[chat.steps.length - 1].card;

/** The chat of the screen's `card`, going on where it was left if there is one. */
export function openChat(chat: Chat | null, card: Fields): Chat {
	const step = { asked: '', card: copy(card) };
	if (!chat) return { steps: [step], left: copy(card), message: '' };
	const edited = !sameFields(card, chat.left) && !sameFields(card, latestCard(chat));
	return { ...chat, steps: edited ? [...chat.steps, step] : chat.steps, left: copy(card) };
}

export const withAnswer = (chat: Chat, asked: string, card: Fields): Chat => ({
	...chat,
	steps: [...chat.steps, { asked, card: copy(card) }],
	message: ''
});

/** Back to how it was at `index`; what came after is gone. */
export const rewound = (chat: Chat, index: number): Chat => ({
	...chat,
	steps: chat.steps.slice(0, index + 1)
});

export const earlierMessages = (chat: Chat): string[] =>
	chat.steps
		.map((step) => step.asked)
		.filter(Boolean)
		.slice(-MAX_EARLIER);
