import { t } from '#lib/i18n/index.ts';
import { language } from '#lib/i18n/language.svelte.ts';
import { dateLocale } from '#lib/period.ts';

/** The calendar day of a moment on this phone, counted in whole days. */
const dayNumber = (date: Date) =>
	Math.round(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000);

/** When somebody last used the app, in words: today, yesterday, or the day. */
export function seen(lastSeenAt: string | null, now: Date = new Date()): string {
	if (!lastSeenAt) return t('never_used');
	const last = new Date(lastSeenAt);
	const days = dayNumber(now) - dayNumber(last);
	if (days <= 0) return t('used_today_status');
	if (days === 1) return t('used_yesterday');
	const sameYear = last.getFullYear() === now.getFullYear();
	return t('last_used', {
		date: last.toLocaleDateString(dateLocale(language.code), {
			day: 'numeric',
			month: 'long',
			year: sameYear ? undefined : 'numeric'
		})
	});
}
