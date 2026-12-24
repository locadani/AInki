/** Cards written by the AI. The server runs with the fake provider: its card is
 * "ev", "casa"; "__problem__" and "__silent__" in the input fail on purpose. */
import { expect, test, type BrowserContext, type Page } from '@playwright/test';

import { VOICE } from '../src/lib/features.ts';

import {
	alert,
	button,
	create,
	field,
	heading,
	join,
	PASSWORD,
	rewrite,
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

const CHAT = 'Change this card';
const box = (page: Page) => field(page, 'What should change?');
/** A card of the chat, small: its name starts with the word and the translation. */
const miniature = (page: Page, translation: string) =>
	page.getByRole('button', { name: new RegExp(`^\\S+ · ${translation}( |$)`) });

/** Sends `message` in the open chat. */
async function ask(page: Page, message: string) {
	await box(page).fill(message);
	await button(page, 'Send').click();
}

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
	await button(page, 'Done').click();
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
		// A recording is not JSON.
		sent.push(route.request().headers()['content-type']?.includes('json') ? route.request().postDataJSON() : 'sound');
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
	// Back, a mic for each field, "Make cards" and "Write it yourself".
	await expect(page.getByRole('button')).toHaveCount(VOICE ? 5 : 3);
	await expect(button(page, 'Say the word')).toHaveCount(VOICE ? 1 : 0);
	await expect(button(page, 'Say the sentence')).toHaveCount(VOICE ? 1 : 0);

	// The sentence is optional: alone it makes nothing.
	await field(page, 'Sentence').fill('Ev büyük.');
	await expect(button(page, 'Make cards')).toBeDisabled();
	await field(page, 'Word').fill('  ');
	await expect(button(page, 'Make cards')).toBeDisabled();
	await field(page, 'Word').fill('ev');
	await expect(button(page, 'Make cards')).toBeEnabled();
	await field(page, 'Sentence').fill('');
	await expect(button(page, 'Make cards')).toBeEnabled();
	await field(page, 'Word').fill('');
	await expect(button(page, 'Make cards')).toBeDisabled();
});

test('a word makes cards to check and save', async ({ page }) => {
	const username = await adding(page);
	const { sent } = await watch(page, CARD_URL);
	await make(page, ' ev ');

	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	expect(sent).toEqual([{ word: 'ev', sentence: '' }]);
	await expect(text(page, 'casa')).toBeVisible();
	// On the card, and on its miniature in the chat.
	await expect(page.getByText(EXPLANATION).first()).toBeVisible();
	await expect(box(page)).toBeVisible();
	await rewrite(page, { Translation: 'la casa' });
	await expect(text(page, 'You edited the card')).toBeVisible();

	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('');
	await expect(field(page, 'Sentence')).toHaveValue('');
	await expect(button(page, 'Make cards')).toBeDisabled();
	expect(stored(username)).toBe('ev/la casa');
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

test('a loading view is shown while the cards are made', async ({ page }) => {
	await adding(page);
	const { sent, release } = await watch(page, CARD_URL, { held: true });
	await field(page, 'Word').fill('ev');
	await button(page, 'Make cards').dblclick();
	await expect(page.getByRole('status')).toHaveText('Making your cards…');
	await expect(text(page, 'The AI is writing the cards for “ev”. This can take a few seconds.')).toBeVisible();
	await expect(page.getByRole('textbox')).toHaveCount(0);
	await expect(button(page, 'Make cards')).toHaveCount(0);
	await expect(button(page, 'Write it yourself')).toHaveCount(0);
	release();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	expect(sent).toHaveLength(1);
});

test('a card is changed by chat on the check screen', async ({ page }) => {
	const username = await checking(page);
	await expect(text(page, 'Say what should change. Each message uses your AI budget.')).toBeVisible();
	await expect(box(page)).toHaveAttribute('maxlength', '500');
	await expect(button(page, 'Send')).toBeDisabled();
	await rewrite(page, { Translation: 'dimora' });

	const { sent } = await watch(page, REGENERATE_URL);
	await ask(page, 'shorter');
	await expect(miniature(page, 'casa')).toHaveCount(2);
	await ask(page, 'simpler');
	await expect(miniature(page, 'casa')).toHaveCount(3);
	const card = { word: 'ev', explanation: EXPLANATION };
	// The first message goes with the card as it was changed by hand.
	expect(sent).toEqual([
		{ ...card, translation: 'dimora', hints: 'shorter', earlier: [] },
		{ ...card, translation: 'casa', hints: 'simpler', earlier: ['shorter'] }
	]);

	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(stored(username)).toBe('ev/casa');
});

test('"Send" tapped twice asks once, and an answer to a chat that was left is dropped', async ({
	page
}) => {
	await checking(page);
	const { sent, release } = await watch(page, REGENERATE_URL, { held: true });
	await box(page).fill('shorter');
	await button(page, 'Send').dblclick();
	await expect(page.getByRole('status')).toHaveText('Changing the card…');
	await button(page, 'Discard and go back').click();

	const answered = page.waitForResponse(REGENERATE_URL);
	release();
	await (await answered).finished();
	await page.waitForTimeout(500);
	await expect(heading(page, 'Decks')).toBeVisible();
	expect(sent).toHaveLength(1);
});

test('a change that fails keeps the message', async ({ page }) => {
	await checking(page);
	await ask(page, '__silent__');
	await expect(alert(page)).toHaveText(SILENT);
	await expect(box(page)).toHaveValue('__silent__');

	await ask(page, '__problem__');
	await expect(dialog(page, 'Problem with the word')).toContainText('We could not work out “ev”.');
	await inDialog(page, 'Problem with the word', 'OK').click();
	await expect(box(page)).toHaveValue('__problem__');

	await answer(page, REGENERATE_URL, 429, limit('day'));
	await button(page, 'Send').click();
	await inDialog(page, 'Daily AI limit reached', 'OK').click();
	await expect(box(page)).toHaveValue('__problem__');
});

test('an earlier card is looked at beside the new one, and rewound to', async ({ page }) => {
	await onCard(page);
	await ask(page, 'shorter');
	await expect(miniature(page, 'casa')).toBeVisible();

	await miniature(page, 'casa').click();
	await expect(page.getByRole('status')).toHaveText('Current card');
	await expect(page.getByRole('status')).toHaveCount(0);

	await miniature(page, 'libro').click();
	await expect(text(page, 'Now')).toBeVisible();
	await expect(text(page, 'The starting card')).toBeVisible();
	await button(page, 'Rewind').click();
	await expect(dialog(page, 'Rewind to this card?')).toContainText('Later messages are deleted.');
	await inDialog(page, 'Rewind to this card?', 'Rewind').click();
	await expect(miniature(page, 'casa')).toHaveCount(0);
	await expect(miniature(page, 'libro')).toHaveCount(1);
});

test('a saved card is changed only on "Save"', async ({ page }) => {
	const username = await onCard(page);
	let puts = 0;
	page.on('request', (request) => (puts += Number(request.method() === 'PUT')));

	await ask(page, 'shorter');
	await expect(miniature(page, 'casa')).toBeVisible();
	expect(puts).toBe(0);
	expect(stored(username)).toBe('kitap/libro');

	await button(page, 'Save').click();
	await expect(button(page, 'ev casa')).toBeVisible();
	expect(stored(username)).toBe('ev/casa');
	expect(puts).toBe(1);
});

test('a replacement that cannot be saved stays on screen to save again', async ({ page }) => {
	const username = await onCard(page);
	await page.route('**/api/notes/*', (route) =>
		route.request().method() === 'PUT' ? route.abort() : route.continue()
	);
	await ask(page, 'shorter');
	await expect(miniature(page, 'casa')).toBeVisible();
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(text(page, 'casa')).toBeVisible();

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
	await button(page, 'Edit the card').click();
	await field(page, 'Translation').fill('dimora');
	await page.reload();
	// Also in the middle of a change by hand.
	await expect(field(page, 'Translation')).toHaveValue('dimora');
	await button(page, 'Done').click();

	await context.clearCookies();
	await button(page, 'Save 2 cards').click();
	await logInAgain(page, context, username);

	await button(page, 'Add a card to Turkish with AI').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(text(page, 'dimora')).toBeVisible();
	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(stored(username)).toBe('ev/dimora');

	// Saved, so nothing is left of it.
	await page.reload();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('');
});

test('a change to a card and its chat outlive the session', async ({ page, context }) => {
	const username = await onCard(page);
	const address = page.url();
	await rewrite(page, { Translation: 'il libro' });
	await box(page).fill('shorter');
	await context.clearCookies();
	await button(page, 'Send').click();
	await logInAgain(page, context, username);

	await page.goto(address);
	await expect(text(page, 'il libro')).toBeVisible();
	await expect(button(page, 'Save')).toBeEnabled();
	await expect(box(page)).toHaveValue('shorter');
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
	await button(page, 'Done').click();
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await button(page, 'kitap libro').click();
	await rewrite(page, { Translation: 'il libro' });
	await button(page, 'Back to the deck').click();
	await button(page, 'kitap libro').click();
	await expect(text(page, 'libro')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();
});

// Voice. The fake microphone makes a sound, and the fake AI hears the word "ev".
// These run only when the microphone is on (src/lib/features.ts).
const voiceTest = VOICE ? test : test.skip;
const VOICE_URL = '**/api/decks/*/ai/voice';
const LISTENING = 'Listening… tap when done';
const BLOCKED = 'Allow the microphone, or type instead.';

/** Keeps the streams the page gets, to see whether the microphone was let go. */
const spyOnMicrophone = (page: Page) =>
	page.addInitScript(() => {
		const streams: MediaStream[] = [];
		(window as any).__streams = streams;
		const get = navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices);
		navigator.mediaDevices.getUserMedia = async (constraints) => {
			const stream = await get(constraints);
			streams.push(stream);
			return stream;
		};
	});

/** How many tracks of the microphone are still live. */
const live = (page: Page) =>
	page.evaluate(
		() =>
			((window as any).__streams as MediaStream[])
				.flatMap((stream) => stream.getTracks())
				.filter((track) => track.readyState === 'live').length
	);

/** Taps a mic and, a moment later, the stop button. */
async function say(page: Page, what: 'word' | 'sentence') {
	await button(page, `Say the ${what}`).click();
	await expect(text(page, LISTENING)).toBeVisible();
	await page.waitForTimeout(300);
	await button(page, 'Stop recording').click();
}

voiceTest('a mic fills its own field with what was heard, and makes no card', async ({ page }) => {
	await adding(page);
	const voice = await watch(page, VOICE_URL);
	await field(page, 'Sentence').fill('Ev büyük.');

	await button(page, 'Say the word').click();
	await expect(text(page, LISTENING)).toBeVisible();
	await expect(text(page, 'Say the word.')).toBeVisible();
	await expect(page.getByRole('textbox')).toHaveCount(0);
	await page.waitForTimeout(300);
	await button(page, 'Stop recording').click();

	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');
	expect(voice.sent).toHaveLength(1);
	// Still the input screen, with the make button now there and the word's mic gone.
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(button(page, 'Say the word')).toHaveCount(0);
	await expect(button(page, 'Make cards')).toBeVisible();
	await expect(page.getByRole('alert')).toHaveCount(0);

	// Typing is still allowed on what was heard.
	await field(page, 'Word').fill('evi');
	await button(page, 'Make cards').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(page.getByText('Heard')).toHaveCount(0);
});

voiceTest('the sentence mic fills the sentence only, and makes no card', async ({ page }) => {
	await adding(page);
	await say(page, 'sentence');
	await expect(field(page, 'Sentence')).toHaveValue('ev');
	await expect(field(page, 'Word')).toHaveValue('');
	await expect(button(page, 'Say the sentence')).toHaveCount(0);
	await expect(button(page, 'Say the word')).toBeVisible();
	await expect(button(page, 'Make cards')).toBeDisabled();
});

voiceTest('the recording goes as one multipart "audio" and the microphone is let go', async ({
	page
}) => {
	await adding(page);
	await spyOnMicrophone(page);
	await page.reload();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	const requests: { type: string; size: number }[] = [];
	await page.route(VOICE_URL, (route) => {
		const request = route.request();
		requests.push({
			type: request.headers()['content-type'] ?? '',
			size: request.postDataBuffer()?.length ?? 0
		});
		return route.continue();
	});

	await button(page, 'Say the word').click();
	await expect(text(page, LISTENING)).toBeVisible();
	expect(await live(page)).toBeGreaterThan(0);
	await page.waitForTimeout(300);
	await button(page, 'Stop recording').click();
	await expect(field(page, 'Word')).toHaveValue('ev');

	expect(requests).toHaveLength(1);
	expect(requests[0].type).toMatch(/^multipart\/form-data; boundary=/);
	expect(requests[0].size).toBeGreaterThan(200);
	expect(await live(page)).toBe(0);
});

voiceTest('a stop and a mic tapped twice send one recording, and nothing can be used meanwhile', async ({
	page
}) => {
	await adding(page);
	await field(page, 'Sentence').fill('Ev büyük.');
	const voice = await watch(page, VOICE_URL, { held: true });

	await button(page, 'Say the word').dblclick();
	await expect(text(page, LISTENING)).toBeVisible();
	await page.waitForTimeout(300);
	await button(page, 'Stop recording').dblclick();

	// On its way: the fields and the mics do not work.
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Word')).toHaveAttribute('readonly', '');
	await expect(field(page, 'Sentence')).toHaveAttribute('readonly', '');
	await expect(button(page, 'Say the word')).toBeDisabled();
	await expect(button(page, 'Write it yourself')).toBeDisabled();
	await expect.poll(() => voice.sent.length).toBe(1);
	voice.release();

	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(field(page, 'Word')).not.toHaveAttribute('readonly', '');
	expect(voice.sent).toHaveLength(1);
});

voiceTest('what is heard is cut to the length of its field', async ({ page }) => {
	await adding(page);
	await answer(page, VOICE_URL, 200, { heard: 'a'.repeat(150) });
	await say(page, 'word');
	await expect(field(page, 'Word')).toHaveValue('a'.repeat(100));

	await page.unroute(VOICE_URL);
	await answer(page, VOICE_URL, 200, { heard: 'b'.repeat(600) });
	await say(page, 'sentence');
	await expect(field(page, 'Sentence')).toHaveValue('b'.repeat(500));
});

voiceTest('a blocked microphone says so, and typing still works', async ({ page }) => {
	await adding(page);
	await page.evaluate(() => {
		navigator.mediaDevices.getUserMedia = () =>
			Promise.reject(new DOMException('no', 'NotAllowedError'));
	});
	const voice = await watch(page, VOICE_URL);
	await field(page, 'Sentence').fill('Ev büyük.');

	await button(page, 'Say the word').click();
	await expect(alert(page)).toHaveText(BLOCKED);
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');

	await field(page, 'Word').fill('ev');
	await button(page, 'Make cards').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	expect(voice.sent).toHaveLength(0);
});

voiceTest('nothing heard says so and keeps what was typed', async ({ page }) => {
	await adding(page);
	await answer(page, VOICE_URL, 400, { error: 'nothing_heard' });
	await field(page, 'Sentence').fill('Ev büyük.');
	await say(page, 'word');

	await expect(alert(page)).toHaveText("We didn't hear you well. Try again.");
	await expect(field(page, 'Word')).toHaveValue('');
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');
	await expect(button(page, 'Say the word')).toBeEnabled();
});

for (const [name, status, body, shown] of [
	['a failed call', 500, { error: 'failed' }, FAILED],
	['a silent AI', 502, { error: 'ai_silent' }, SILENT]
] as const) {
	voiceTest(`${name} on a recording says so and keeps what was typed`, async ({ page }) => {
		await adding(page);
		await answer(page, VOICE_URL, status, body);
		await field(page, 'Word').fill('ev');
		await say(page, 'sentence');
		await expect(alert(page)).toHaveText(shown);
		await expect(field(page, 'Word')).toHaveValue('ev');
		await expect(field(page, 'Sentence')).toHaveValue('');
	});
}

voiceTest('the limit shows its popup on a recording', async ({ page }) => {
	await adding(page);
	await answer(page, VOICE_URL, 429, limit('day'));
	await field(page, 'Sentence').fill('Ev büyük.');
	await say(page, 'word');
	await expect(dialog(page, 'Daily AI limit reached')).toBeVisible();
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');
});

voiceTest('a recording stops by itself at 60 seconds', async ({ page }) => {
	await adding(page);
	await page.clock.install();
	const voice = await watch(page, VOICE_URL);
	await button(page, 'Say the word').click();
	await expect(text(page, LISTENING)).toBeVisible();
	await page.clock.runFor(59_000);
	await expect(text(page, LISTENING)).toBeVisible();
	expect(voice.sent).toHaveLength(0);
	await page.clock.runFor(1_500);
	await expect(field(page, 'Word')).toHaveValue('ev');
	expect(voice.sent).toHaveLength(1);
});

voiceTest('leaving the screen cancels the recording and lets the microphone go', async ({ page }) => {
	await adding(page);
	await spyOnMicrophone(page);
	await page.reload();
	const voice = await watch(page, VOICE_URL);
	await button(page, 'Say the word').click();
	await expect(text(page, LISTENING)).toBeVisible();
	expect(await live(page)).toBeGreaterThan(0);

	await button(page, 'Back to decks').click();
	await expect(heading(page, 'Decks')).toBeVisible();
	await expect.poll(() => live(page)).toBe(0);
	await page.waitForTimeout(500);
	expect(voice.sent).toHaveLength(0);
});

/** On the add screen of a deck that has a card with the word "ev". */
async function withEv(page: Page): Promise<string> {
	const username = await adding(page);
	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('ev');
	await field(page, 'Translation').fill('casa');
	await button(page, 'Done').click();
	await button(page, 'Save 2 cards').click();
	await expect(text(page, '2 cards saved to Turkish')).toBeVisible();
	return username;
}

/** How many times the AI was asked for a card from here on. */
function aiCalls(page: Page): () => number {
	let calls = 0;
	page.on('request', (request) => {
		if (request.url().endsWith('/ai/card')) calls += 1;
	});
	return () => calls;
}

const listed = (page: Page) => heading(page, 'Already in this deck');

test('a word already in the deck is shown before the AI is asked', async ({ page }) => {
	await withEv(page);
	const calls = aiCalls(page);
	await make(page, ' EV ', 'Ev büyük.');
	await expect(listed(page)).toBeVisible();
	await expect(miniature(page, 'casa')).toBeVisible();

	await button(page, 'Back to the word').click();
	await expect(field(page, 'Word')).toHaveValue(' EV ');
	await expect(field(page, 'Sentence')).toHaveValue('Ev büyük.');
	// The list is left behind: "back" now leaves the screen.
	await button(page, 'Make cards').click();
	await expect(listed(page)).toBeVisible();
	await page.goBack();
	await expect(field(page, 'Word')).toHaveValue(' EV ');
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
	expect(calls()).toBe(0);
});

test('a new card is made for a word already in the deck when asked', async ({ page }) => {
	await withEv(page);
	const calls = aiCalls(page);
	await make(page, 'ev');
	await button(page, 'Make new card').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	expect(calls()).toBe(1);
});

test('a card of the list is opened, changed and returned from', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
	await rewrite(page, { Translation: 'dimora' });
	await button(page, 'Save').click();
	await expect(miniature(page, 'dimora')).toBeVisible();

	await miniature(page, 'dimora').click();
	await button(page, 'Back to the cards').click();
	await expect(listed(page)).toBeVisible();
	await miniature(page, 'dimora').click();
	await page.goBack();
	await expect(listed(page)).toBeVisible();
});

test('deleting the last card of the list returns to the word', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await button(page, 'Delete card').click();
	await inDialog(page, 'Delete this card?', 'Delete').click();
	await expect(field(page, 'Word')).toHaveValue('ev');
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('a word that cannot be looked for is not sent to the AI', async ({ page }) => {
	await withEv(page);
	const calls = aiCalls(page);
	await page.route('**/notes/same*', (route) => route.abort());
	await make(page, 'ev');
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Word')).toHaveValue('ev');
	expect(calls()).toBe(0);
});

test('"Make cards" tapped twice looks for the word once', async ({ page }) => {
	await withEv(page);
	await field(page, 'Word').fill('ev');
	await button(page, 'Make cards').dblclick();
	await expect(listed(page)).toBeVisible();
	await page.goBack();
	await expect(field(page, 'Word')).toHaveValue('ev');
});

test('a reload on a card of the list shows the word again', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
	await page.reload();
	await expect(field(page, 'Word')).toHaveValue('ev');
});

/** Holds back every change of a note until the returned function is called. */
async function holdChanges(page: Page): Promise<() => Promise<void>> {
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route('**/api/notes/*', async (route) => {
		if (route.request().method() === 'GET') return route.continue();
		await held;
		await route.continue();
	});
	return async () => {
		const answered = page.waitForResponse((response) => response.url().includes('/api/notes/'));
		release();
		await answered;
	};
}

test('a save answered after the card was left changes its row and nothing else', async ({
	page
}) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await rewrite(page, { Translation: 'dimora' });
	const answer = await holdChanges(page);
	await button(page, 'Save').click();
	await button(page, 'Back to the cards').click();
	await answer();
	await expect(miniature(page, 'dimora')).toBeVisible();
	await expect(listed(page)).toBeVisible();
});

test('a delete answered after the card was left takes its row away', async ({ page }) => {
	await withEv(page);
	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('ev');
	await field(page, 'Translation').fill('dimora');
	await button(page, 'Done').click();
	await button(page, 'Save 2 cards').click();
	await expect(field(page, 'Word')).toHaveValue('');
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	const answer = await holdChanges(page);
	await button(page, 'Delete card').click();
	await inDialog(page, 'Delete this card?', 'Delete').click();
	await page.goBack();
	await expect(listed(page)).toBeVisible();
	await answer();
	await expect(miniature(page, 'casa')).toBeHidden();
	await expect(miniature(page, 'dimora')).toBeVisible();
	await expect(listed(page)).toBeVisible();
});

test('the sentence box is as wide as the line and grows taller with its text', async ({ page }) => {
	await page.setViewportSize({ width: 390, height: 844 });
	await adding(page);
	const sentence = field(page, 'Sentence');
	const size = async (label: string) => (await field(page, label).boundingBox())!;
	const word = await size('Word');
	const empty = await size('Sentence');
	expect(empty.width).toBe(word.width);
	expect(empty.height).toBe(word.height);

	await sentence.fill('Ev çok büyük ve çok güzel. '.repeat(8));
	const long = await size('Sentence');
	expect(long.width).toBe(word.width);
	expect(long.height).toBeGreaterThan(empty.height * 2);
	// All of the text shows: nothing to scroll to, either way.
	expect(
		await sentence.evaluate(
			(box) => box.scrollWidth <= box.clientWidth && box.scrollHeight <= box.clientHeight
		)
	).toBe(true);

	await sentence.fill('');
	expect((await size('Sentence')).height).toBe(empty.height);

	// It wraps, but it stays one sentence: no line breaks, typed or pasted.
	await sentence.fill('Ev');
	await sentence.press('Enter');
	await expect(sentence).toHaveValue('Ev');
	await sentence.fill('Ev\nbüyük.');
	await expect(sentence).toHaveValue('Ev büyük.');
});

/** Steps of the history that are left behind are passed over, not shown. */
const forward = (page: Page) => page.evaluate(() => history.forward());
const inputOfEv = async (page: Page) => {
	await expect(field(page, 'Word')).toHaveValue('ev');
	await expect(listed(page)).toBeHidden();
};

test('forward after saving new cards does not bring the old list back', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await button(page, 'Make new card').click();
	await button(page, 'Save 2 cards').click();
	await expect(text(page, '2 cards saved to Turkish')).toBeVisible();
	await forward(page);
	await page.waitForTimeout(500);
	await expect(listed(page)).toBeHidden();
	await expect(field(page, 'Word')).toHaveValue('');
	await button(page, 'Back to decks').click();
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('forward to a deleted card stays one "back" from the word', async ({ page }) => {
	await withEv(page);
	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('ev');
	await field(page, 'Translation').fill('dimora');
	await button(page, 'Done').click();
	await button(page, 'Save 2 cards').click();
	await expect(field(page, 'Word')).toHaveValue('');
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await button(page, 'Delete card').click();
	await inDialog(page, 'Delete this card?', 'Delete').click();
	await expect(listed(page)).toBeVisible();
	await forward(page);
	await page.waitForTimeout(500);
	await button(page, 'Back to the word').click();
	await inputOfEv(page);
});

test('after a reload on a card, one "back" leaves the screen', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
	await page.reload();
	await inputOfEv(page);
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('forward after "Make new card" does not cover the new cards', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await miniature(page, 'casa').click();
	await button(page, 'Back to the cards').click();
	await button(page, 'Make new card').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	for (let i = 0; i < 2; i++) {
		await forward(page);
		await page.waitForTimeout(500);
	}
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(heading(page, 'Edit card')).toBeHidden();
});

test('a card of the list that cannot be loaded can be left', async ({ page }) => {
	await withEv(page);
	await make(page, 'ev');
	await page.route('**/api/notes/*', (route) => route.abort());
	await miniature(page, 'casa').click();
	await expect(alert(page)).toHaveText(FAILED);
	await button(page, 'Back to the cards').click();
	await expect(listed(page)).toBeVisible();
});

test('the page of a card that cannot be loaded leads to the decks', async ({ page }) => {
	await onCard(page);
	await page.route('**/api/notes/*', (route) => route.abort());
	await page.reload();
	await expect(alert(page)).toHaveText(FAILED);
	await button(page, 'Back to decks').click();
	await expect(heading(page, 'Decks')).toBeVisible();
});
