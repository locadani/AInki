/** The settings of a deck as they are typed, and what is sent from them. */

/** What `GET /api/decks/{id}/settings` answers and `PUT` takes. */
export interface Settings {
	new_per_day: number;
	reviews_per_day: number;
	retention_percent: number;
	learning_steps: number[];
	relearning_step: number;
	max_interval_years: number;
	level: string;
	focus: string;
	detail: string;
	ai_note: string;
}

export type Typed = ReturnType<typeof asTyped>;

export const LEVELS = ['A1', 'A2', 'B1', 'B2', 'C1', 'C2'];
export const DETAILS = ['short', 'normal', 'detailed'];

export function asTyped(settings: Settings) {
	return {
		level: settings.level,
		focus: settings.focus,
		detail: settings.detail,
		note: settings.ai_note,
		newPerDay: String(settings.new_per_day),
		reviews: String(settings.reviews_per_day),
		retention: String(settings.retention_percent),
		steps: settings.learning_steps.join(', '),
		relearn: String(settings.relearning_step),
		longest: String(settings.max_interval_years)
	};
}

/** What a new deck starts with: the server's own defaults, and no level or detail yet. */
export const starting = (): Typed => ({
	level: '',
	focus: '',
	detail: '',
	note: '',
	newPerDay: '20',
	reviews: '200',
	retention: '90',
	steps: '1, 10',
	relearn: '10',
	longest: '100'
});

/** The whole number typed, or nothing. The server pulls it into its range. */
export function number(typed: string): number | undefined {
	const value = Math.trunc(Number(typed.trim().replace(',', '.')));
	if (!typed.trim() || Number.isNaN(value)) return undefined;
	return Math.max(-Number.MAX_SAFE_INTEGER, Math.min(value, Number.MAX_SAFE_INTEGER));
}

/** The settings to send, or nothing when one is missing. */
export function toSettings(form: Typed): Settings | undefined {
	const numbers = {
		new_per_day: number(form.newPerDay),
		reviews_per_day: number(form.reviews),
		retention_percent: number(form.retention),
		relearning_step: number(form.relearn),
		max_interval_years: number(form.longest)
	};
	const steps = form.steps
		.split(/[\s,]+/)
		.filter(Boolean)
		.map(number);
	if (!steps.length || [...Object.values(numbers), ...steps].includes(undefined)) return undefined;
	if (!form.level || !form.detail) return undefined;
	return {
		...(numbers as Record<keyof typeof numbers, number>),
		learning_steps: steps as number[],
		level: form.level,
		focus: form.focus,
		detail: form.detail,
		ai_note: form.note
	};
}
