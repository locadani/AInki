/** Who is logged in. */
import { ApiError, api, onLoggedOut } from './api';
import { setLanguage, useBrowserLanguage } from './i18n/index.ts';

/** What `GET /api/me` answers. */
export interface Me {
	id: string;
	username: string;
	is_admin: boolean;
	app_language: string;
	day_start_hour: number;
	time_zone: string;
}

/**
 * Kept while this browser has a session, so that an ended one can be told from
 * none at all: the cookie itself cannot be read.
 */
const HAD_SESSION = 'had_session';

export const session = $state<{
	me: Me | null;
	/** What the "Log in" screen has to tell. */
	notice: 'ended' | 'password_saved' | null;
	/** Whether the server could not say who is logged in. */
	failed: boolean;
}>({ me: null, notice: null, failed: false });

/**
 * Asks who is logged in, which also renews the cookie, applies their language
 * and tells the server where the phone now is.
 */
export async function loadMe(): Promise<void> {
	let me: Me;
	try {
		me = await api<Me>('GET', '/api/me');
	} catch (error) {
		session.failed = !(error instanceof ApiError && error.code === 'not_logged_in');
		throw error;
	}
	localStorage.setItem(HAD_SESSION, 'true');
	setLanguage(me.app_language);
	Object.assign(session, { me, notice: null, failed: false });

	const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
	if (timeZone !== me.time_zone) {
		// Nothing the user asked for, so a failure waits for the next start.
		await api('PATCH', '/api/me', { time_zone: timeZone }).catch(() => {});
	}
}

/**
 * Whether the session is still on. Unlike `session`, which a screen being taken
 * away still sees as it was, this is right when an ended session takes it away.
 */
export function hasSession(): boolean {
	return localStorage.getItem(HAD_SESSION) !== null;
}

/** Forgets the user, once their session is over. */
export function forget(): void {
	localStorage.removeItem(HAD_SESSION);
	Object.assign(session, { me: null, notice: null, failed: false });
	useBrowserLanguage();
}

onLoggedOut(() => {
	// Nobody was logged in: there is no session to have ended.
	if (!session.me && !localStorage.getItem(HAD_SESSION)) return;
	forget();
	session.notice = 'ended';
});
