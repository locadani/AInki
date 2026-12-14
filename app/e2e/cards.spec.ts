import { expect, test, type Page } from '@playwright/test';

import { alert, button, create, field, heading, join, row, sql } from './helpers';

const EMPTY = 'Fill in all the fields.';
const FAILED = 'Something went wrong. Try again.';

/** A card in the list of a deck: the word, then the translation. */
const card = (page: Page, word: string, translation: string) =>
	button(page, `${word} ${translation}`);

/** Opens the check screen of a deck to write a card by hand. */
async function writeIn(page: Page, deck: string) {
	await button(page, `Add a card to ${deck} with AI`).click();
	await button(page, 'Write it yourself').click();
}

async function fill(page: Page, word: string, translation: string, explanation = '') {
	await field(page, 'Word').fill(word);
	await field(page, 'Translation').fill(translation);
	await field(page, 'Explanation').fill(explanation);
}

/** A new account with the deck "Turkish", on the check screen. */
async function writing(page: Page) {
	await join(page);
	await create(page, 'Turkish');
	await writeIn(page, 'Turkish');
}

/** The notes in the deck of the logged in user with this word. */
const noteCount = (username: string) =>
	Number(
		sql(
			`select count(*) from notes n join decks d on d.id = n.deck_id
			 join users u on u.id = d.user_id where u.username = '${username}'`
		)
	);

test('a card is written by hand, found, changed and deleted', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await button(page, 'Add a card to Turkish with AI').click();
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	// Writing with AI comes later: nothing of it shows.
	await expect(page.getByRole('textbox')).toHaveCount(0);
	await expect(page.getByRole('button')).toHaveCount(2);

	await button(page, 'Write it yourself').click();
	await expect(heading(page, 'Cards for Turkish')).toBeVisible();
	await expect(page.getByText(/Heard|You typed/)).toHaveCount(0);
	await expect(button(page, 'Regenerate')).toHaveCount(0);
	await expect(page.getByText(/Makes 2 cards:/)).toHaveText(
		'Makes 2 cards: Word → Translation and Translation → Word. Both show the explanation on the back.'
	);
	for (const label of ['Word', 'Translation', 'Explanation']) {
		await expect(field(page, label)).toHaveValue('');
		await expect(field(page, label)).toHaveAttribute('maxlength', '10000');
	}

	await fill(page, 'kitap', '', 'Masada kitap var.\nC’è un libro sul tavolo.');
	await button(page, 'Save 2 cards').click();
	await expect(alert(page)).toHaveText(EMPTY);
	await expect(field(page, 'Word')).toHaveValue('kitap');
	await expect(field(page, 'Explanation')).toHaveValue(
		'Masada kitap var.\nC’è un libro sul tavolo.'
	);

	await field(page, 'Translation').fill('libro');
	await button(page, 'Done editing').click();
	await expect(page.getByRole('textbox')).toHaveCount(0);
	await expect(page.getByText('kitap', { exact: true })).toBeVisible();
	await expect(page.getByText('libro', { exact: true })).toBeVisible();
	await button(page, 'Edit').click();
	await expect(field(page, 'Translation')).toHaveValue('libro');
	await button(page, 'Save 2 cards').click();

	// Still adding.
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	await expect(heading(page, 'Add to Turkish')).toBeVisible();
	await button(page, 'Write it yourself').click();
	await expect(field(page, 'Word')).toHaveValue('');
	await expect(page.getByRole('status')).toHaveCount(0);
	await fill(page, 'masa', 'tavolo');
	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	await button(page, 'Back to decks').click();

	await row(page, 'Turkish').click();
	await expect(card(page, 'kitap', 'libro')).toBeVisible();
	await expect(card(page, 'masa', 'tavolo')).toBeVisible();
	await field(page, 'Search cards').fill('LIB');
	await expect(card(page, 'masa', 'tavolo')).toHaveCount(0);
	await expect(card(page, 'kitap', 'libro')).toBeVisible();
	await field(page, 'Search cards').fill('a&b #1');
	await expect(page.getByText('No cards match your search.')).toBeVisible();
	await expect(card(page, 'kitap', 'libro')).toHaveCount(0);
	await expect(alert(page)).toHaveCount(0);
	await field(page, 'Search cards').fill('');
	await expect(card(page, 'masa', 'tavolo')).toBeVisible();

	await card(page, 'kitap', 'libro').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
	await expect(field(page, 'Word')).toHaveValue('kitap');
	await expect(field(page, 'Translation')).toHaveValue('libro');
	await expect(button(page, 'Save')).toBeDisabled();
	await expect(button(page, 'Regenerate with AI')).toHaveCount(0);
	await field(page, 'Translation').fill('il libro');
	await expect(button(page, 'Save')).toBeEnabled();
	await field(page, 'Translation').fill('libro');
	await expect(button(page, 'Save')).toBeDisabled();

	await field(page, 'Translation').fill('il libro');
	await field(page, 'Word').fill(' ');
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(EMPTY);
	await expect(field(page, 'Word')).toHaveValue(' ');
	await expect(field(page, 'Translation')).toHaveValue('il libro');
	await field(page, 'Word').fill('kitap');
	await button(page, 'Save').click();
	await expect(heading(page, 'Turkish')).toBeVisible();
	await expect(card(page, 'kitap', 'il libro')).toBeVisible();

	await card(page, 'kitap', 'il libro').click();
	await button(page, 'Delete card').click();
	const dialog = page.getByRole('dialog', { name: 'Delete this card?' });
	await expect(dialog).toContainText('Both directions are deleted.');
	await dialog.getByRole('button', { name: 'Cancel' }).click();
	await expect(dialog).toHaveCount(0);
	await button(page, 'Delete card').click();
	await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(heading(page, 'Turkish')).toBeVisible();
	await expect(card(page, 'masa', 'tavolo')).toBeVisible();
	await expect(card(page, 'kitap', 'il libro')).toHaveCount(0);

	// The deck is there once: the first "Back" leaves it.
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('a deck without cards shows only the search', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await expect(field(page, 'Search cards')).toBeVisible();
	await expect(page.getByText('No cards match your search.')).toHaveCount(0);
	await expect(button(page, 'Study')).toHaveCount(0);
});

test('"Save" tapped twice gives one note', async ({ page }) => {
	const username = await join(page);
	await create(page, 'Turkish');
	await writeIn(page, 'Turkish');
	await fill(page, 'ev', 'casa');

	let sent = 0;
	await page.route('**/api/decks/*/notes', async (route) => {
		sent += 1;
		await new Promise((resolve) => setTimeout(resolve, 300));
		await route.continue();
	});
	await button(page, 'Save 2 cards').dblclick();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(sent).toBe(1);
	expect(noteCount(username)).toBe(1);
});

test('a save whose answer was lost keeps what was corrected since', async ({ page }) => {
	const username = await join(page);
	await create(page, 'Turkish');
	await writeIn(page, 'Turkish');
	await fill(page, 'ev', 'csa');

	// The server makes the note, but the app never hears of it.
	await page.route('**/api/decks/*/notes', async (route) => {
		await route.fetch();
		await route.abort();
	});
	await button(page, 'Save 2 cards').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Translation')).toHaveValue('csa');
	await page.unroute('**/api/decks/*/notes');

	await field(page, 'Translation').fill('casa');
	await button(page, 'Save 2 cards').click();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	expect(noteCount(username)).toBe(1);
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await expect(card(page, 'ev', 'casa')).toBeVisible();
});

test('a change that cannot be sent keeps the text', async ({ page }) => {
	await writing(page);
	await fill(page, 'ev', 'casa');
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await card(page, 'ev', 'casa').click();
	await field(page, 'Explanation').fill('Ev büyük.');

	await page.route('**/api/notes/*', (route) => route.abort());
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Explanation')).toHaveValue('Ev büyük.');

	await button(page, 'Delete card').click();
	const dialog = page.getByRole('dialog', { name: 'Delete this card?' });
	await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(dialog.getByRole('alert')).toHaveText(FAILED);
});

test('a card that cannot be loaded says that something went wrong', async ({ page }) => {
	await join(page);
	await page.goto('/cards/00000000-0000-0000-0000-000000000000');
	await expect(alert(page)).toHaveText(FAILED);
});

/** A new account with the card "ev", on the screen of that card, from its deck. */
async function onCard(page: Page) {
	await writing(page);
	await fill(page, 'ev', 'casa');
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	await row(page, 'Turkish').click();
	await card(page, 'ev', 'casa').click();
	await expect(heading(page, 'Edit card')).toBeVisible();
}

/** Holds requests to `url` back until the function it returns is called. */
async function hold(page: Page, url: string) {
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route(url, async (route) => {
		if (route.request().method() !== 'GET') await held;
		await route.continue();
	});
	return release;
}

for (const [name, leave] of [
	['saving', (page: Page) => field(page, 'Word').fill('at').then(() => button(page, 'Save').click())],
	['the back arrow', (page: Page) => button(page, 'Back to the deck').click()]
] as const) {
	test(`after ${name} on a card, the first "Back" leaves the deck`, async ({ page }) => {
		await onCard(page);
		await leave(page);
		await expect(heading(page, 'Turkish')).toBeVisible();
		await page.goBack();
		await expect(heading(page, 'Decks')).toBeVisible();
	});
}

test('a card opened by its address leads to its deck', async ({ page }) => {
	await onCard(page);
	const address = page.url();

	await page.goto(address);
	await button(page, 'Back to the deck').click();
	await expect(heading(page, 'Turkish')).toBeVisible();

	// Back on the card with the deck ahead: the arrow still leads to the deck.
	await page.goBack();
	await expect(heading(page, 'Edit card')).toBeVisible();
	await button(page, 'Back to the deck').click();
	await expect(heading(page, 'Turkish')).toBeVisible();

	await page.goto(address);
	await field(page, 'Word').fill('at');
	await button(page, 'Save').click();
	await expect(card(page, 'at', 'casa')).toBeVisible();
});

test('a card left while it is being saved stays left', async ({ page }) => {
	await onCard(page);
	const release = await hold(page, '**/api/notes/*');
	await field(page, 'Word').fill('at');
	await button(page, 'Save').click();
	await button(page, 'Back to the deck').click();
	await expect(heading(page, 'Turkish')).toBeVisible();

	const answered = page.waitForResponse((response) => response.request().method() === 'PUT');
	release();
	await (await answered).finished();
	// Time for the app to act on the answer: it must not go back once more.
	await page.waitForTimeout(500);
	await expect(heading(page, 'Turkish')).toBeVisible();
});

test('nothing can be typed while a new card is being saved', async ({ page }) => {
	await writing(page);
	await fill(page, 'ev', 'casa');
	const release = await hold(page, '**/api/decks/*/notes');
	await button(page, 'Save 2 cards').click();
	for (const label of ['Word', 'Translation', 'Explanation']) {
		await expect(field(page, label)).not.toBeEditable();
	}
	release();
	await expect(page.getByRole('status')).toHaveText('2 cards saved to Turkish');
	await button(page, 'Write it yourself').click();
	await expect(field(page, 'Word')).toBeEditable();
});

test('nothing can be typed while a change is being saved', async ({ page }) => {
	await onCard(page);
	await field(page, 'Word').fill(' ');
	const release = await hold(page, '**/api/notes/*');
	await button(page, 'Save').click();
	for (const label of ['Word', 'Translation', 'Explanation']) {
		await expect(field(page, label)).not.toBeEditable();
	}
	// The save is refused: the fields can be corrected.
	release();
	await expect(alert(page)).toHaveText(EMPTY);
	await expect(field(page, 'Word')).toBeEditable();
});
