/** Studying, as the server and the screens speak of it. */
import { t } from './i18n/index.ts';

export interface StudyCard {
	card_id: string;
	/** The fields on each side, in the order of the card's layout. */
	front: string[];
	back: string[];
	/** Seconds until the card comes back, for Again, Hard, Good and Easy. */
	previews: number[];
	/** The card's last review, sent back with a rating exactly as it came. */
	seen: string | null;
}

/** What `GET /api/decks/{id}/study` answers. */
export interface Study {
	/** `null` when there is nothing left to study. */
	card: StudyCard | null;
	day_start_hour: number;
}

/** What is said when there is nothing left to study in the deck. */
export function doneText(name: string, dayStartHour: number): string {
	const time = `${String(dayStartHour).padStart(2, '0')}:00`;
	return t('done_today_text', { name, time });
}
