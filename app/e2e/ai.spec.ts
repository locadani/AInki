/** Cards written by the AI. The server runs with the fake provider: its card is
 * "ev", "casa"; "__problem__" and "__silent__" in the input fail on purpose. */
import { expect, test, type BrowserContext, type Page } from '@playwright/test';

import {
	alert,
	button,
	create,
	field,
	heading,
	join,
	PASSWORD,
	row,
	sql
} from './helpers';

const CARD_URL = '**/api/decks/*/ai/card';
const REGENERATE_URL = '**/api/decks/*/ai/regenerate';
const SILENT = "The AI didn't answer. Try again.";
const FAILED = 'Something went wrong. Try again.';
const EXPLANATION = 'Ev büyük.\nLa casa è grande.';

const dialog = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true });
const inDialog = (page: Page, title: string, name: string) =>
	dialog(page, title).getByRole('button', { name, exact: true });
const text = (page: Page, value: string) => page.getByText(value, { exact: true });

/** A new account with the deck "Turkish", on its add screen. */
async function adding(page: Page): Promise<string> {
	const username = await join(page);
	await create(page, 'Turkish');
	await button(page, 'Add a card to Turkish with AI').click();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	return username;
}

/** Makes cards from what the two fields are given. */
async function make(page: Page, word: string, sentence = '') {
	await field(page, 'Word').fill(word);
	await field(page, 'Sentence').fill(sentence);
	await button(page, 'Make cards').click();
}

/** On the check screen of the fake's card, made from the word "ev". */
async function checking(page: Page): Promise<string> {
	const username = await adding(page);
	await make(page, 'ev');
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	return username;
}

/** On the screen of the card "kitap", written by hand. */
async function onCard(page: Page): Promise<string> {
	const username = await adding(page);
	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('kitap');
	await field(page, 'Translation').fill('libro');
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await button(page, 'kitap libro').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
	return username;
}

/** The fields of the only note of a user, as they are stored. */
const stored = (username: string) =>
	sql(
		`select n.fields->>'Word' || '/' || (n.fields->>'Translation') from notes n
		 join decks d on d.id = n.deck_id
		 join users u on u.id = d.user_id where u.username = '${username}'`
	);

/** The requests sent to `url`, whose answers wait until `release` is called. */
async function watch(page: Page, url: string, { held = false } = {}) {
	const sent: any[] = [];
	let release = () => {};
	const waiting = new Promise<void>((resolve) => (release = resolve));
	if (!held) release();
	await page.route(url, async (route) => {
		sent.push(route.request().postDataJSON());
		await waiting;
		await route.continue();
	});
	return { sent, release };
}

/** The server answers `url` with `status` and `body`. */
const answer = (page: Page, url: string, status: number, body: object) =>
	page.route(url, (route) => route.fulfill({ status, json: body }));

const limit = (period: 'day' | 'month') => ({
	error: 'ai_limit',
	used_today: 250_000,
	left_today: 0,
	used_month: 1_840_000,
	left_month: 3_160_000,
	period
});

async function logInAgain(page: Page, context: BrowserContext, username: string) {
	await expect(heading(page, 'Log in')).toBeVisible();
	await expect(alert(page)).toHaveText('Please log in again.');
	await field(page, 'Username').fill(username);
	await field(page, 'Password').fill(PASSWORD);
	await button(page, 'Log in').click();
	await expect(heading(page, 'Decks')).toBeVisible();
}

test('the add screen asks for a word, and a sentence if there is one', async ({ page }) => {
	await adding(page);
	await expect(text(page, 'Add what you know')).toBeVisible();
	await expect(
		text(
			page,
			"The word, and a sentence with it if you have one. Type or say them. The spelling doesn't have to be right."
		)
	).toBeVisible();
	await expect(field(page, 'Word')).toHaveAttribute('maxlength', '100');
	await expect(field(page, 'Word')).toHaveAttribute('placeholder', 'As you heard it');
	await expect(field(page, 'Sentence')).toHaveAttribute('maxlength', '500');
	await expect(field(page, 'Sentence')).toHaveAttribute('placeholder', 'A sentence with the word');
	await expect(page.getByRole('textbox')).toHaveCount(2);
	// Back and "Write it yourself": no mic yet, and nothing to make cards from.
	await expect(page.getByRole('button')).toHaveCount(2);

	// The sentence is optional: alone it makes nothing.
	await field(page, 'Sentence').fill('Ev büyük.');
	await expect(button(page, 'Make cards')).toHaveCount(0);
	await field(page, 'Word').fill('  ');
	await expect(button(page, 'Make cards')).toHaveCount(0);
	await field(page, 'Word').fill('ev');
	await expect(button(page, 'Make cards')).toBeVisible();
	await field(page, 'Sentence').fill('');
	await expect(button(page, 'Make cards')).toBeVisible();
	await field(page, 'Word').fill('');
	await expect(button(page, 'Make cards')).toHaveCount(0);
});

test('a word makes cards to check and save', async ({ page }) => {
	const username = await adding(page);
	const { sent } = await watch(page, CARD_URL);
	await make(page, ' ev ');

	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(text(page, 'You typed the word “ev”')).toBeVisible();
	await expect(text(page, 'Word: ev, with a new example sentence')).toBeVisible();
	expect(sent).toEqual([{ word: 'ev', sentence: '' }]);
	await expect(page.getByRole('textbox')).toHaveCount(0);
	await expect(text(page, 'casa')).toBeVisible();
	await expect(page.getByText(EXPLANATION)).toBeVisible();
	await expect(button(page, 'Regenerate')).toBeVisible();
	await button(page, 'Edit').click();
	await field(page, 'Translation').fill('la casa');
	await button(page, 'Done editing').click();

	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('');
	await expect(field(page, 'Sentence')).toHaveValue('');
	await expect(button(page, 'Make cards')).toHaveCount(0);
	expect(stored(username)).toBe('ev/la casa');
});

for (const [name, word, sentence, typed, understood] of [
	[
		'a word and a sentence',
		'ev',
		'Ev büyük.',
		'You typed the word “ev” and the sentence “Ev büyük.”',
		'Word: ev, checked against your sentence, which is the example'
	],
	[
		'a misspelled word and a sentence',
		'evv',
		'Ev büyük.',
		'You typed the word “evv” and the sentence “Ev büyük.”',
		'Word: ev (spelling fixed from your sentence), with your sentence as the example'
	],
	[
		'a misspelled word alone',
		'evv',
		'',
		'You typed the word “evv”',
		'Word: ev (spelling fixed), with a new example sentence'
	],
	[
		'a word in capitals',
		'EV',
		'',
		'You typed the word “EV”',
		'Word: ev, with a new example sentence'
	]
]) {
	test(`the check screen says what was understood from ${name}`, async ({ page }) => {
		await adding(page);
		await make(page, word, sentence);
		await expect(text(page, typed)).toBeVisible();
		await expect(text(page, understood)).toBeVisible();
	});
}

test('a Turkish capital İ is no spelling mistake', async ({ page }) => {
	await adding(page);
	await answer(page, CARD_URL, 200, {
		word: 'iğne',
		translation: 'ago',
		explanation: '',
		understood_word: 'iğne',
		from_sentence: false
	});
	await make(page, 'İğne');
	await expect(text(page, 'Word: iğne, with a new example sentence')).toBeVisible();
});

test('a problem with the word shows a popup and keeps the text', async ({ page }) => {
	await adding(page);
	await make(page, '__problem__');
	const popup = dialog(page, 'Problem with the word');
	await expect(popup).toContainText(
		'We could not work out “__problem__”. Check the spelling, or say the word again.'
	);
	await inDialog(page, 'Problem with the word', 'OK').click();
	await expect(popup).toHaveCount(0);
	await expect(field(page, 'Word')).toHaveValue('__problem__');
});

test('an AI that does not answer says so above "Make cards"', async ({ page }) => {
	await adding(page);
	await make(page, 'ev', '__silent__');
	await expect(alert(page)).toHaveText(SILENT);
	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(field(page, 'Sentence')).toHaveValue('__silent__');
	const error = await alert(page).boundingBox();
	const tapped = await button(page, 'Make cards').boundingBox();
	expect(error!.y).toBeLessThan(tapped!.y);

	await page.route(CARD_URL, (route) => route.abort());
	await button(page, 'Make cards').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Word')).toHaveValue('ev');
});

for (const [period, title, when] of [
	['day', 'Daily AI limit reached', 'tomorrow'],
	['month', 'Monthly AI limit reached', 'next month']
] as const) {
	test(`the ${period}'s limit shows what was used and what is left`, async ({ page }) => {
		await adding(page);
		await answer(page, CARD_URL, 429, limit(period));
		await make(page, 'ev');
		const popup = dialog(page, title);
		await expect(popup).toContainText(
			`AI cards are available again ${when}. You can still study and write cards yourself.`
		);
		for (const line of [
			'Used today$0.25',
			'Left today$0.00',
			'Used this month$1.84',
			'Left this month$3.16'
		]) {
			await expect(popup).toContainText(line);
		}
		await inDialog(page, title, 'OK').click();
		await expect(popup).toHaveCount(0);
		await expect(field(page, 'Word')).toHaveValue('ev');
	});
}

test('"Make cards" tapped twice asks once', async ({ page }) => {
	await adding(page);
	const { sent, release } = await watch(page, CARD_URL, { held: true });
	await field(page, 'Word').fill('ev');
	await button(page, 'Make cards').dblclick();
	await expect(button(page, 'Make cards')).toBeDisabled();
	await expect(field(page, 'Word')).not.toBeEditable();
	await expect(field(page, 'Sentence')).not.toBeEditable();
	await expect(button(page, 'Write it yourself')).toBeDisabled();
	release();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	expect(sent).toHaveLength(1);
});

test('a card is regenerated on the check screen', async ({ page }) => {
	const username = await checking(page);
	await button(page, 'Edit').click();
	await field(page, 'Translation').fill('dimora');
	await button(page, 'Done editing').click();

	const { sent } = await watch(page, REGENERATE_URL);
	await button(page, 'Regenerate').click();
	await expect(dialog(page, 'Regenerate this card?')).toContainText(
		'This uses your AI budget. Your card stays as it is until you confirm the new one.'
	);
	await expect(field(page, 'Hints (optional)')).toHaveAttribute(
		'placeholder',
		'For example: use a simpler sentence'
	);
	await expect(field(page, 'Hints (optional)')).toHaveAttribute('maxlength', '500');
	await inDialog(page, 'Regenerate this card?', 'Cancel').click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	expect(sent).toHaveLength(0);

	await button(page, 'Regenerate').click();
	await field(page, 'Hints (optional)').fill('shorter');
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	const result = dialog(page, 'Replace your card?');
	await expect(result).toContainText('casa');
	await expect(result).toContainText(EXPLANATION);
	expect(sent).toEqual([
		{ word: 'ev', translation: 'dimora', explanation: EXPLANATION, hints: 'shorter' }
	]);
	await inDialog(page, 'Replace your card?', 'Keep old').click();
	await expect(text(page, 'dimora')).toBeVisible();

	await button(page, 'Regenerate').click();
	await expect(field(page, 'Hints (optional)')).toHaveValue('');
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await inDialog(page, 'Replace your card?', 'Replace').click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	await expect(text(page, 'casa')).toBeVisible();
	// The new version may have another example, so this is no longer said.
	await expect(page.getByText(/^Word: ev,/)).toHaveCount(0);
	await expect(text(page, 'You typed the word “ev”')).toBeVisible();

	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(stored(username)).toBe('ev/casa');
});

test('"Regenerate" tapped twice asks once, and a cancelled answer is dropped', async ({ page }) => {
	await checking(page);
	const { sent, release } = await watch(page, REGENERATE_URL, { held: true });
	await button(page, 'Regenerate').click();
	await inDialog(page, 'Regenerate this card?', 'Regenerate').dblclick();
	await expect(dialog(page, 'Regenerating…')).toBeVisible();
	await inDialog(page, 'Regenerating…', 'Cancel').click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	const answered = page.waitForResponse(REGENERATE_URL);
	release();
	await (await answered).finished();
	await page.waitForTimeout(500);
	await expect(page.getByRole('dialog')).toHaveCount(0);
	expect(sent).toHaveLength(1);
});

test('a regeneration that fails keeps the hints', async ({ page }) => {
	await checking(page);
	await button(page, 'Regenerate').click();
	await field(page, 'Hints (optional)').fill('__silent__');
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await expect(dialog(page, 'Regenerate this card?').getByRole('alert')).toHaveText(SILENT);
	await expect(field(page, 'Hints (optional)')).toHaveValue('__silent__');

	await field(page, 'Hints (optional)').fill('__problem__');
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await expect(dialog(page, 'Problem with the word')).toContainText('We could not work out “ev”.');
	await inDialog(page, 'Problem with the word', 'OK').click();
	await expect(field(page, 'Hints (optional)')).toHaveValue('__problem__');

	await answer(page, REGENERATE_URL, 429, limit('day'));
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await inDialog(page, 'Daily AI limit reached', 'OK').click();
	await expect(field(page, 'Hints (optional)')).toHaveValue('__problem__');
	await inDialog(page, 'Regenerate this card?', 'Cancel').click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('a saved card is regenerated and saved only on "Replace"', async ({ page }) => {
	const username = await onCard(page);
	let puts = 0;
	page.on('request', (request) => (puts += Number(request.method() === 'PUT')));

	await button(page, 'Regenerate with AI').click();
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await inDialog(page, 'Replace your card?', 'Keep old').click();
	await expect(field(page, 'Word')).toHaveValue('kitap');
	await expect(button(page, 'Save')).toBeDisabled();
	expect(puts).toBe(0);
	expect(stored(username)).toBe('kitap/libro');

	await button(page, 'Regenerate with AI').click();
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await inDialog(page, 'Replace your card?', 'Replace').click();
	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(field(page, 'Translation')).toHaveValue('casa');
	await expect(heading(page, 'Edit card')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();
	await expect.poll(() => stored(username)).toBe('ev/casa');
	expect(puts).toBe(1);
});

test('a replacement that cannot be saved stays on screen to save again', async ({ page }) => {
	const username = await onCard(page);
	await page.route('**/api/notes/*', (route) =>
		route.request().method() === 'PUT' ? route.abort() : route.continue()
	);
	await button(page, 'Regenerate with AI').click();
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await inDialog(page, 'Replace your card?', 'Replace').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Word')).toHaveValue('ev');

	await page.unroute('**/api/notes/*');
	await button(page, 'Save').click();
	await expect(button(page, 'ev casa')).toBeVisible();
	expect(stored(username)).toBe('ev/casa');
});

test('typed text outlives the session', async ({ page, context }) => {
	const username = await adding(page);
	await field(page, 'Word').fill('ev');
	await field(page, 'Sentence').fill('Ev büyük.');
	await context.clearCookies();
	await button(page, 'Make cards').click();
	await logInAgain(page, context, username);

	await button(page, 'Add a card to Turkish with AI').click();
	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');
});

test('the card being checked outlives the session and a reload', async ({ page, context }) => {
	const username = await checking(page);
	await button(page, 'Edit').click();
	await field(page, 'Translation').fill('dimora');
	await page.reload();
	await expect(field(page, 'Translation')).toHaveValue('dimora');

	await context.clearCookies();
	await button(page, 'Save 2 cards').click();
	await logInAgain(page, context, username);

	await button(page, 'Add a card to Turkish with AI').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(field(page, 'Translation')).toHaveValue('dimora');
	await expect(text(page, 'You typed the word “ev”')).toBeVisible();
	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(stored(username)).toBe('ev/dimora');

	// Saved, so nothing is left of it.
	await page.reload();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('');
});

test('a change to a card and its hints outlive the session', async ({ page, context }) => {
	const username = await onCard(page);
	const address = page.url();
	await field(page, 'Translation').fill('il libro');
	await button(page, 'Regenerate with AI').click();
	await field(page, 'Hints (optional)').fill('shorter');
	await context.clearCookies();
	await inDialog(page, 'Regenerate this card?', 'Regenerate').click();
	await logInAgain(page, context, username);

	await page.goto(address);
	await expect(field(page, 'Translation')).toHaveValue('il libro');
	await expect(button(page, 'Save')).toBeEnabled();
	await button(page, 'Regenerate with AI').click();
	await expect(field(page, 'Hints (optional)')).toHaveValue('shorter');
});

test('what is left on purpose is not kept', async ({ page }) => {
	await checking(page);
	await button(page, 'Discard and go back').click();
	await button(page, 'Add a card to Turkish with AI').click();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('');

	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('kitap');
	await field(page, 'Translation').fill('libro');
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await button(page, 'kitap libro').click();
	await field(page, 'Translation').fill('il libro');
	await button(page, 'Back to the deck').click();
	await button(page, 'kitap libro').click();
	await expect(field(page, 'Translation')).toHaveValue('libro');
});
