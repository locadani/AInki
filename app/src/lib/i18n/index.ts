/** The app's texts, one file per language. No text is written in a component. */
import de from './de.json';
import en from './en.json';
import it from './it.json';
import { language } from './language.svelte';
import tr from './tr.json';

const texts: Record<string, Record<string, string>> = { en, it, de, tr };

/** Switches every text on screen. A language the app lacks means English. */
export function setLanguage(code: string): void {
	language.code = Object.hasOwn(texts, code) ? code : 'en';
	if (typeof document !== 'undefined') document.documentElement.lang = language.code;
}

/** The language before logging in: the browser's. */
export function useBrowserLanguage(): void {
	setLanguage(browserLanguage());
}

/** The text of `key`, with each `{name}` replaced by `params.name`. */
export function t(key: string, params: Record<string, string | number> = {}): string {
	const text = texts[language.code][key] ?? key;
	return text.replace(/\{(\w+)\}/g, (whole, name) => String(params[name] ?? whole));
}

/** The message for an error code. A code without one of its own is `failed`. */
export function errorText(code: string): string {
	const key = `error.${code}`;
	return t(Object.hasOwn(en, key) ? key : 'error.failed');
}

/** The first of the browser's languages that the app has. */
function browserLanguage(): string {
	const codes = (globalThis.navigator?.languages ?? []).map((tag) => tag.split('-')[0]);
	return codes.find((code) => Object.hasOwn(texts, code)) ?? 'en';
}

useBrowserLanguage();
