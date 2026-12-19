import { afterEach, describe, expect, it, vi } from 'vitest';

import de from './de.json';
import en from './en.json';
import it_ from './it.json';
import tr from './tr.json';
import { errorText, setLanguage, t } from './index';

const others: Record<string, Record<string, string>> = { it: it_, de, tr };
const english: Record<string, string> = en;

/** The `{placeholders}` of a text, in a fixed order. */
const placeholders = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort();

/** The codes of `core::Error` that the app shows as a message of its own. */
const codes = [
	'wrong_login',
	'not_logged_in',
	'suspended',
	'username_taken',
	'username_is_email',
	'deck_name_taken',
	'empty_fields',
	'password_too_short',
	'wrong_current_password',
	'bad_prompt_file',
	'bad_date',
	'nothing_heard',
	'dead_link',
	'ai_silent',
	'failed'
];

/** The messages the app raises by itself. */
const appCodes = ['password_mismatch', 'mic_blocked', 'bad_amount', 'bad_days'];

afterEach(() => {
	setLanguage('en');
	vi.unstubAllGlobals();
	vi.resetModules();
});

describe.each(Object.entries(others))('%s.json', (_, texts) => {
	it('has the same keys as en.json', () => {
		expect(Object.keys(texts).sort()).toEqual(Object.keys(english).sort());
	});

	it('has the same placeholders in every text', () => {
		for (const [key, text] of Object.entries(english)) {
			expect(placeholders(texts[key] ?? ''), key).toEqual(placeholders(text));
		}
	});

	it('leaves no text empty', () => {
		for (const [key, text] of Object.entries(texts)) {
			expect(text.trim(), key).not.toBe('');
		}
	});
});

describe('t', () => {
	it('fills in the placeholders', () => {
		expect(t('what_is', { name: 'Reviews per day' })).toBe('What is Reviews per day?');
	});

	it('follows the chosen language, which the page declares', () => {
		setLanguage('it');
		expect(t('save')).toBe('Salva');
		expect(document.documentElement.lang).toBe('it');
	});

	it('uses English for a language it does not have', () => {
		setLanguage('fr');
		expect(t('save')).toBe('Save');
		expect(document.documentElement.lang).toBe('en');
	});

	it.each([
		[['de-CH', 'en'], 'Speichern'],
		[['fr-FR', 'tr-TR', 'it'], 'Kaydet'],
		[['fr-FR'], 'Save']
	])('starts in the language of a browser set to %j', async (languages, save) => {
		vi.stubGlobal('navigator', { languages });
		vi.resetModules();
		const fresh = await import('./index');
		expect(fresh.t('save')).toBe(save);
	});
});

describe('errorText', () => {
	it.each([...codes, ...appCodes])('has a message for %s', (code) => {
		expect(english[`error.${code}`]).toBeTruthy();
		expect(errorText(code)).toBe(english[`error.${code}`]);
	});

	it.each(['unknown_code', 'not_found', 'stale', 'word_problem', 'ai_limit'])(
		'says that something went wrong for %s',
		(code) => {
			expect(errorText(code)).toBe(errorText('failed'));
			expect(errorText(code)).toBe('Something went wrong. Try again.');
		}
	);

	it('asks to log in again when the session ended', () => {
		expect(errorText('not_logged_in')).toBe('Please log in again.');
	});

	it('is translated', () => {
		setLanguage('it');
		expect(errorText('unknown_code')).toBe(it_['error.failed']);
	});
});
