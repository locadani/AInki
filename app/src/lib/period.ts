/** The periods of the user list. Days are UTC dates, as the server counts them. */
export type Mode = 'day' | 'week' | 'month' | 'year';

const DAY = 24 * 60 * 60 * 1000;

const parse = (date: string) => {
	const [year, month, day] = date.split('-').map(Number);
	return Date.UTC(year, month - 1, day);
};
const iso = (time: number) => new Date(time).toISOString().slice(0, 10);

/**
 * The first and last day (both included, as `YYYY-MM-DD`) of the period that is
 * `offset` periods away from the one holding `today`. Weeks start on Monday.
 */
export function range(mode: Mode, offset: number, today: string): [string, string] {
	const now = new Date(parse(today));
	if (mode === 'day') {
		const day = iso(now.getTime() + offset * DAY);
		return [day, day];
	}
	if (mode === 'week') {
		const monday = now.getTime() - ((now.getUTCDay() + 6) % 7) * DAY + offset * 7 * DAY;
		return [iso(monday), iso(monday + 6 * DAY)];
	}
	if (mode === 'year') {
		const year = now.getUTCFullYear() + offset;
		return [iso(Date.UTC(year, 0, 1)), iso(Date.UTC(year, 11, 31))];
	}
	const month = now.getUTCMonth() + offset;
	const year = now.getUTCFullYear();
	return [iso(Date.UTC(year, month, 1)), iso(Date.UTC(year, month + 1, 0))];
}

/** What the stepper says about a period, in the words of `locale`. */
export function periodLabel(mode: Mode, offset: number, today: string, locale: string): string {
	const [from, to] = range(mode, offset, today);
	const show = (date: string, options: Intl.DateTimeFormatOptions) =>
		new Date(parse(date)).toLocaleDateString(locale, { timeZone: 'UTC', ...options });
	if (mode === 'day') return show(from, { day: 'numeric', month: 'long', year: 'numeric' });
	if (mode === 'year') return show(from, { year: 'numeric' });
	if (mode === 'month') return show(from, { month: 'long', year: 'numeric' });
	return `${show(from, { day: 'numeric', month: 'short' })} – ${show(to, {
		day: 'numeric',
		month: 'short',
		year: 'numeric'
	})}`;
}

/** Today's date in UTC. */
export const todayUtc = () => new Date().toISOString().slice(0, 10);

/** The date format of a language: English as in the mockups, "14 December". */
export const dateLocale = (code: string) => (code === 'en' ? 'en-GB' : code);
