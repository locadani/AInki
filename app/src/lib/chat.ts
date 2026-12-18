/** A card and the chat that changes it: what was asked, what was edited by hand,
 * and the card after each. The screen holds it, so that its draft keeps it. */
import type { Fields } from './cards.ts';

export interface Step {
	/** Empty for the first card and for a change made by hand. */
	asked: string;
	/** Whether the learner changed the card by hand. */
	edited?: boolean;
	card: Fields;
}

export interface Chat {
	/** Never empty: the last one is the card as it is now. */
	steps: Step[];
	/** What is typed and not yet answered. */
	message: string;
	/** The card in the boxes while it is edited by hand. */
	editing: Fields | null;
}

/** As many earlier messages as the server takes. */
const MAX_EARLIER = 10;

const copy = ({ word, translation, explanation }: Fields): Fields => ({
	word,
	translation,
	explanation
});

const sameFields = (a: Fields, b: Fields) =>
	a.word === b.word && a.translation === b.translation && a.explanation === b.explanation;

const blank = (): Fields => ({ word: '', translation: '', explanation: '' });

export const latestCard = (chat: Chat): Fields => chat.steps[chat.steps.length - 1].card;

export const startChat = (card: Fields): Chat => ({
	steps: [{ asked: '', card: copy(card) }],
	message: '',
	editing: null
});

/** The chat of a card still to be written by hand. */
export const startByHand = (): Chat => ({ ...startChat(blank()), editing: blank() });

export const startEditing = (chat: Chat): Chat => ({ ...chat, editing: copy(latestCard(chat)) });

export function doneEditing(chat: Chat): Chat {
	const { editing } = chat;
	if (!editing) return chat;
	const latest = latestCard(chat);
	if (sameFields(editing, latest)) return { ...chat, editing: null };
	// Written by hand, what was typed first is where the card starts.
	if (chat.steps.length === 1 && sameFields(latest, blank())) {
		return { ...startChat(editing), message: chat.message };
	}
	const step = { asked: '', edited: true, card: copy(editing) };
	return { ...chat, steps: [...chat.steps, step], editing: null };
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
