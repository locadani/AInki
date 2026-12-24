/// <reference types="@sveltejs/kit" />

declare global {
	namespace App {
		/** The step of the add screen: the list of the cards with the word, or one of them. */
		interface PageState {
			same?: boolean;
			card?: string;
		}
	}
}

export {};
