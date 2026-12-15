/** Decks as `GET /api/decks` lists them, and how they sit inside each other. */

export interface Deck {
	id: string;
	/** `null` for a top deck. */
	parent_id: string | null;
	name: string;
}

/** A deck in the list of them, with what it has to study today. */
export interface ListedDeck extends Deck {
	counts: { new: number; learn: number; due: number };
}

export type Node<T extends Deck = Deck> = T & { children: Node<T>[] };

/** A language as `GET /api/languages` lists it. */
export interface Language {
	code: string;
	english_name: string;
}

/**
 * The top decks, each with the decks inside it, in the order given. A deck
 * whose parent is not in the list is left out, with everything inside it.
 */
export function tree<T extends Deck>(decks: T[]): Node<T>[] {
	const nodes = new Map<string, Node<T>>(
		decks.map((deck) => [deck.id, { ...deck, children: [] }])
	);
	const top: Node<T>[] = [];
	for (const node of nodes.values()) {
		if (node.parent_id === null) top.push(node);
		else nodes.get(node.parent_id)?.children.push(node);
	}
	return top;
}

/**
 * The decks as rows, each followed by those inside it. Only the decks in `open`
 * show theirs; without `open`, all of them do.
 */
export function rows<T extends Deck>(
	nodes: Node<T>[],
	open?: string[],
	level = 0
): { deck: Node<T>; level: number }[] {
	return nodes.flatMap((deck) => [
		{ deck, level },
		...(!open || open.includes(deck.id) ? rows(deck.children, open, level + 1) : [])
	]);
}

/** The names of every deck inside `id`, at any depth. */
export function namesInside(decks: Deck[], id: string): string[] {
	const deck = rows(tree(decks)).find((row) => row.deck.id === id)?.deck;
	return rows(deck?.children ?? []).map((row) => row.deck.name);
}

/** The name of a deck after those of the decks it is in: "Turkish › Verbs". */
export function path(decks: Deck[], id: string): string {
	const names: string[] = [];
	let deck = decks.find((deck) => deck.id === id);
	while (deck) {
		names.unshift(deck.name);
		const parent = deck.parent_id;
		deck = decks.find((deck) => deck.id === parent);
	}
	return names.join(' › ');
}

/** The name of a language in the language of the app. */
export function languageName(code: string, englishName: string, appLanguage: string): string {
	const names = new Intl.DisplayNames([appLanguage], { type: 'language', fallback: 'none' });
	return names.of(code) ?? englishName;
}
