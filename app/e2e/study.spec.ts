import { expect, test, type Page } from '@playwright/test';

import { alert, button, create, field, heading, join, row, sql } from './helpers';

const FAILED = 'Something went wrong. Try again.';
const EXPLANATION = 'Ev büyük.\nLa casa è grande.';
const DONE = "You have finished today's cards for Turkish. More are ready after 04:00.";

/** A rating button: its name, then when the card would come back. */
const rating = (page: Page, name: string) =>
	page.getByRole('button', { name: new RegExp(`^${name}\\s*\\d`) });

const shown = (page: Page, text: string) => page.getByText(text, { exact: true });

const nothing = (page: Page) => page.getByRole('dialog', { name: 'Nothing to study' });

const reviewCount = (username: string) =>
	Number(
		sql(
			`select count(*) from reviews r join cards c on c.id = r.card_id
			 join notes n on n.id = c.note_id join decks d on d.id = n.deck_id
			 join users u on u.id = d.user_id where u.username = '${username}'`
		)
	);

/** Shows the answer and waits until a tap on a rating counts. */
async function reveal(page: Page) {
	await button(page, 'Show answer').click();
	await page.waitForTimeout(400);
}

/** A new account with the deck "Turkish" and one note in it, on the decks screen. */
async function withNote(page: Page, explanation = EXPLANATION): Promise<string> {
	const username = await join(page);
	await create(page, 'Turkish');
	await button(page, 'Add a card to Turkish with AI').click();
	await button(page, 'Write it yourself').click();
	await field(page, 'Word').fill('ev');
	await field(page, 'Translation').fill('casa');
	await field(page, 'Explanation').fill(explanation);
	await button(page, 'Done').click();
	await button(page, 'Save 2 cards').click();
	await button(page, 'Back to decks').click();
	return username;
}

/** The same, on the first card of the deck with its answer shown. */
async function answering(page: Page, explanation?: string): Promise<string> {
	const username = await withNote(page, explanation);
	await row(page, 'Turkish').click();
	await button(page, 'Study').click();
	await reveal(page);
	return username;
}

test('the cards of a deck are studied until it is done for today', async ({ page }) => {
	await withNote(page);
	await expect(row(page, 'Turkish')).toHaveText(/Turkish\s*2\s*new\s*0\s*learn\s*0\s*due/);
	await row(page, 'Turkish').click();
	await button(page, 'Study').click();

	// Word to Translation first: only the word until the answer is asked for.
	await expect(heading(page, 'Turkish')).toBeVisible();
	await expect(shown(page, 'ev')).toBeVisible();
	await expect(shown(page, 'casa')).toHaveCount(0);
	await expect(page.getByText('La casa è grande.')).toHaveCount(0);
	await expect(rating(page, 'Again')).toHaveCount(0);

	await reveal(page);
	await expect(shown(page, 'ev')).toBeVisible();
	await expect(shown(page, 'casa')).toBeVisible();
	await expect(page.getByText('La casa è grande.')).toBeVisible();
	await expect(button(page, 'Show answer')).toHaveCount(0);
	await expect(rating(page, 'Again')).toHaveText(/^Again\s*1 min$/);
	await expect(rating(page, 'Hard')).toHaveText(/^Hard\s*6 min$/);
	await expect(rating(page, 'Good')).toHaveText(/^Good\s*10 min$/);
	await expect(rating(page, 'Easy')).toHaveText(/^Easy\s*\d+ days$/);
	await rating(page, 'Easy').click();

	// The reverse card, its answer hidden again.
	await expect(shown(page, 'casa')).toBeVisible();
	await expect(shown(page, 'ev')).toHaveCount(0);
	await reveal(page);
	await expect(shown(page, 'ev')).toBeVisible();
	await rating(page, 'Easy').click();

	await expect(page.getByRole('status')).toContainText('Done for today');
	await expect(page.getByRole('status')).toContainText(DONE);
	await expect(button(page, 'Show answer')).toHaveCount(0);

	await button(page, 'Back to the deck').click();
	await button(page, 'Study').click();
	await expect(nothing(page)).toContainText(DONE);
	await nothing(page).getByRole('button', { name: 'OK' }).click();
	await expect(nothing(page)).toHaveCount(0);

	// The study screen is left behind: "Back" goes on to the decks.
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
	await expect(row(page, 'Turkish')).toHaveText(/Turkish\s*0\s*new\s*0\s*learn\s*0\s*due/);
});

test('a card rated Again comes back and can be rated again', async ({ page }) => {
	const username = await answering(page);
	await rating(page, 'Again').click();
	await reveal(page);
	await rating(page, 'Easy').click();

	// Due in a minute, and nothing else is left.
	await expect(shown(page, 'ev')).toBeVisible();
	await reveal(page);
	await rating(page, 'Easy').click();
	await expect(page.getByRole('status')).toContainText('Done for today');
	expect(reviewCount(username)).toBe(3);
});

test('"Show answer" tapped twice rates nothing', async ({ page }) => {
	const username = await withNote(page);
	await row(page, 'Turkish').click();
	await button(page, 'Study').click();
	const show = button(page, 'Show answer');
	const box = (await show.boundingBox())!;
	// Off the centre, where a rating button appears; in the middle is a gap.
	const position = { x: box.width / 8, y: box.height / 2 };
	let sent = 0;
	page.on('request', (request) => {
		if (request.url().endsWith('/review')) sent += 1;
	});
	await show.dblclick({ position });
	await expect(rating(page, 'Again')).toBeVisible();
	// Time for a rating to arrive, had one been sent.
	await page.waitForTimeout(500);
	expect(sent).toBe(0);
	expect(reviewCount(username)).toBe(0);
	await expect(shown(page, 'ev')).toBeVisible();
});

test('a rating tapped twice gives one review', async ({ page }) => {
	const username = await answering(page);
	let sent = 0;
	await page.route('**/api/cards/*/review', async (route) => {
		sent += 1;
		await new Promise((resolve) => setTimeout(resolve, 300));
		await route.continue();
	});
	await rating(page, 'Easy').dblclick();
	await expect(button(page, 'Show answer')).toBeVisible();
	expect(sent).toBe(1);
	expect(reviewCount(username)).toBe(1);
});

test('a rating that cannot be sent keeps the card', async ({ page }) => {
	const username = await answering(page);
	await page.route('**/api/cards/*/review', (route) => route.abort());
	await rating(page, 'Good').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(shown(page, 'ev')).toBeVisible();
	await expect(shown(page, 'casa')).toBeVisible();
	// The message is just above the buttons.
	const message = (await alert(page).boundingBox())!;
	const buttons = (await rating(page, 'Good').boundingBox())!;
	expect(message.y + message.height).toBeLessThanOrEqual(buttons.y);

	await page.unroute('**/api/cards/*/review');
	await rating(page, 'Good').click();
	await expect(button(page, 'Show answer')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);
	expect(reviewCount(username)).toBe(1);
});

test('a rating stored without the next card arriving is not stored twice', async ({ page }) => {
	const username = await answering(page);
	await page.route('**/api/decks/*/study', (route) => route.abort());
	await rating(page, 'Easy').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(shown(page, 'ev')).toBeVisible();

	await page.unroute('**/api/decks/*/study');
	await rating(page, 'Easy').click();
	await expect(button(page, 'Show answer')).toBeVisible();
	await expect(shown(page, 'casa')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);
	expect(reviewCount(username)).toBe(1);
});

test('a card rated elsewhere meanwhile just gives way to the next', async ({ page, context }) => {
	const username = await answering(page);
	const other = await context.newPage();
	await other.goto(page.url());
	await reveal(other);
	await rating(other, 'Easy').click();
	await expect(shown(other, 'casa')).toBeVisible();

	await rating(page, 'Again').click();
	await expect(button(page, 'Show answer')).toBeVisible();
	await expect(shown(page, 'casa')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);
	expect(reviewCount(username)).toBe(1);
});

/** The id of the open deck, from the address of its study screen. */
const openDeck = (page: Page) => new URL(page.url()).pathname.split('/')[2];

test('a card deleted elsewhere meanwhile just gives way to the next', async ({ page }) => {
	const username = await answering(page);
	const answer = await page.request.get(`/api/decks/${openDeck(page)}/study`);
	const { card } = await answer.json();
	sql(`update cards set deleted_at = now() where id = '${card.card_id}'`);

	await rating(page, 'Good').click();
	await expect(button(page, 'Show answer')).toBeVisible();
	await expect(shown(page, 'casa')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);
	expect(reviewCount(username)).toBe(0);
});

test('a rating for a deck deleted elsewhere says so and keeps the card', async ({ page }) => {
	await answering(page);
	const deleted = await page.request.delete(`/api/decks/${openDeck(page)}`);
	expect(deleted.ok()).toBe(true);

	await rating(page, 'Good').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(shown(page, 'ev')).toBeVisible();
});

test('the rating buttons stay in reach on a long card', async ({ page }) => {
	const lines = Array.from({ length: 60 }, (_, n) => `Line ${n + 1}`).join('\n');
	await answering(page, lines);
	for (const name of ['Again', 'Hard', 'Good', 'Easy']) {
		await expect(rating(page, name)).toBeInViewport({ ratio: 1 });
	}
	// The card can still be read to its end, above the buttons.
	await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight));
	const end = (await page.getByText('Line 60').boundingBox())!;
	const buttons = (await rating(page, 'Good').boundingBox())!;
	expect(end.y + end.height).toBeLessThanOrEqual(buttons.y);
});

test('"Study" that gets no answer says so and stays on the deck', async ({ page }) => {
	await withNote(page);
	await row(page, 'Turkish').click();
	await page.route('**/api/decks/*/study', (route) => route.abort());
	await button(page, 'Study').click();
	await expect(alert(page)).toHaveText(FAILED);
	await expect(field(page, 'Search cards')).toBeVisible();

	await page.unroute('**/api/decks/*/study');
	await button(page, 'Study').click();
	await expect(button(page, 'Show answer')).toBeVisible();
	// Opened from the deck, the arrow goes back to it, so it is there once.
	await button(page, 'Back to the deck').click();
	await expect(field(page, 'Search cards')).toBeVisible();
	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
});
