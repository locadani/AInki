/** What a note says, as the server takes and gives it. */
export interface Fields {
	word: string;
	translation: string;
	explanation: string;
}

/** A note as the server gives it. */
export interface Note extends Fields {
	id: string;
	deck_id: string;
}

/** A card as the AI proposes it. Nothing is saved until the learner saves it. */
export interface Proposal extends Fields {
	/** The word the AI took to be wanted, spelling corrected. It may be empty. */
	understood_word: string;
	/** Whether the learner gave a sentence. */
	from_sentence: boolean;
}
