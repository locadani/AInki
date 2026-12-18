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

/** The languages as they are chosen from: by the names they have in the app's language. */
export function languageChoices(languages: Language[], appLanguage: string) {
	const named = languages.map(({ code, english_name }) => ({
		code,
		english_name,
		name: languageName(code, english_name, appLanguage)
	}));
	const lower = (text: string) => text.toLocaleLowerCase(appLanguage);
	return {
		// Two codes can have the same name; it is listed once.
		names: [...new Set(named.map((one) => one.name))].sort((a, b) =>
			a.localeCompare(b, appLanguage)
		),
		/** The code of the language typed, or nothing when it is none of the list. */
		codeOf(typed: string): string {
			const text = typed.trim();
			const found =
				named.find((one) => lower(one.name) === lower(text)) ??
				named.find((one) => one.english_name.toLowerCase() === text.toLowerCase());
			return found?.code ?? '';
		},
		nameOf: (code: string) => named.find((one) => one.code === code)?.name ?? code
	};
}
