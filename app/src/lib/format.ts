import { dateLocale } from './period.ts';

/** A day as the server writes it, `2027-01-31`, in the app's language. */
export const day = (iso: string, language: string): string =>
	new Date(`${iso}T00:00:00Z`).toLocaleDateString(dateLocale(language), {
		day: 'numeric',
		month: 'short',
		year: 'numeric',
		timeZone: 'UTC'
	});

/** Money as the server counts it, millionths of a dollar, rounded to cents. */
export function money(micros: number): string {
	return `$${(Math.round(micros / 10_000) / 100).toFixed(2)}`;
}

/** Dollars as typed, like `2.50` or `3`, in millionths; `null` when it is no amount. */
export function dollarsToMicros(text: string): number | null {
	const typed = text.trim();
	return /^(\d+\.?\d{0,6}|\.\d{1,6})$/.test(typed) ? Math.round(Number(typed) * 1_000_000) : null;
}

/** Millionths of a dollar as a field holds them, rounded to cents: `2.50`. */
export const dollars = (micros: number): string => (Math.round(micros / 10_000) / 100).toFixed(2);

const SECONDS_PER_DAY = 24 * 60 * 60;

/**
 * How long until a card comes back, in the largest unit that fits: minutes under
 * a day, then days, months and years. `t` gives the words; one of a unit has a
 * text of its own, as a language may need.
 */
export function interval(
	seconds: number,
	t: (key: string, params: Record<string, number>) => string
): string {
	if (seconds < SECONDS_PER_DAY) {
		return t('interval.minutes', { n: Math.max(1, Math.round(seconds / 60)) });
	}
	const counted = (one: string, many: string, n: number) => t(n === 1 ? one : many, { n });
	const days = Math.round(seconds / SECONDS_PER_DAY);
	if (days < 30) return counted('interval.day', 'interval.days', days);
	const months = Math.round((days * 12) / 365);
	if (months < 12) return counted('interval.month', 'interval.months', months);
	return counted('interval.year', 'interval.years', Math.round(days / 365));
}
