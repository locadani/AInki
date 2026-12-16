import { expect, test, type Page } from '@playwright/test';

import { alert, button, chooseSettings, create, field, heading, join, newDeck, row } from './helpers';

const TAKEN = 'You already have a deck with that name.';
const EMPTY = 'Fill in all the fields.';

async function openMenu(page: Page, entry: string) {
	await button(page, 'Deck options').click();
	await button(page, entry).click();
}

test('decks are made, nested, renamed and deleted', async ({ page }) => {
	await join(page);
	await expect(page.getByText('No decks yet')).toBeVisible();
	await expect(page.getByText('Create a deck to start adding words.')).toBeVisible();
	await expect(button(page, 'New deck')).toHaveCount(2);

	await create(page, 'Turkish');
	await expect(row(page, 'Turkish')).toHaveText(/Turkish\s*0\s*new\s*0\s*learn\s*0\s*due/);
	await expect(page.getByText('No decks yet')).toHaveCount(0);
	await expect(button(page, 'Show decks inside Turkish')).toHaveCount(0);

	await newDeck(page);
	await field(page, 'Name').fill('Verbs');
	await field(page, 'Parent deck (optional)').selectOption({ label: 'Turkish' });
	await expect(page.getByText('Learning Turkish from Italian, like the top deck.')).toBeVisible();
	await expect(field(page, 'Learning language')).toHaveCount(0);
	await button(page, 'Create deck').click();

	// Closed until the chevron is tapped, and it stays as it was left.
	await expect(row(page, 'Turkish')).toBeVisible();
	await expect(row(page, 'Verbs')).toHaveCount(0);
	await button(page, 'Show decks inside Turkish').click();
	await expect(row(page, 'Verbs')).toBeVisible();
	await page.reload();
	await expect(row(page, 'Verbs')).toBeVisible();
	await button(page, 'Show decks inside Turkish').click();
	await expect(row(page, 'Verbs')).toHaveCount(0);
	await page.reload();
	await expect(row(page, 'Turkish')).toBeVisible();
	await expect(row(page, 'Verbs')).toHaveCount(0);

	await create(page, 'Irregular', 'Turkish › Verbs');
	await create(page, 'German');

	await newDeck(page);
	await field(page, 'Name').fill('turkish');
	await field(page, 'Learning language').fill('Turkish');
	await field(page, 'Starting language').fill('Italian');
	await chooseSettings(page);
	await button(page, 'Create deck').click();
	await expect(alert(page)).toHaveText(TAKEN);
	await expect(field(page, 'Name')).toHaveValue('turkish');
	await expect(field(page, 'Learning language')).toHaveValue('Turkish');
	await expect(field(page, 'Starting language')).toHaveValue('Italian');
	await button(page, 'Back to decks').click();

	await row(page, 'German').click();
	await expect(heading(page, 'German')).toBeVisible();
	await openMenu(page, 'Rename deck');
	const rename = page.getByRole('dialog', { name: 'Rename deck' });
	await expect(rename.getByLabel('Deck name')).toHaveValue('German');
	await rename.getByLabel('Deck name').fill('Turkish');
	await rename.getByRole('button', { name: 'Rename', exact: true }).click();
	await expect(rename.getByRole('alert')).toHaveText(TAKEN);
	await expect(rename.getByLabel('Deck name')).toHaveValue('Turkish');
	await rename.getByLabel('Deck name').fill('Deutsch');
	await rename.getByRole('button', { name: 'Rename', exact: true }).click();
	await expect(rename).toHaveCount(0);
	await expect(heading(page, 'Deutsch')).toBeVisible();

	await openMenu(page, 'Delete deck');
	const alone = page.getByRole('dialog', { name: 'Delete Deutsch?' });
	await expect(alone).toContainText('The deck and all its cards are deleted.');
	await alone.getByRole('button', { name: 'Cancel' }).click();
	await expect(alone).toHaveCount(0);
	await button(page, 'Back to decks').click();
	await expect(row(page, 'Deutsch')).toBeVisible();

	await row(page, 'Turkish').click();
	await openMenu(page, 'Delete deck');
	const parent = page.getByRole('dialog', { name: 'Delete Turkish?' });
	await expect(parent).toContainText(
		'The decks inside it (Verbs, Irregular) and all their cards are deleted too.'
	);
	await parent.getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(page).toHaveURL('/');
	await expect(row(page, 'Deutsch')).toBeVisible();
	await expect(row(page, 'Turkish')).toHaveCount(0);
});

test('the deck menu has only what works, and closes on a tap elsewhere', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();

	await button(page, 'Deck options').click();
	await expect(button(page, 'Deck settings')).toBeVisible();
	await expect(button(page, 'Export deck')).toBeVisible();
	await page.mouse.click(100, 600);
	await expect(button(page, 'Deck settings')).toHaveCount(0);
});

test('a deck is downloaded as an Anki file and "exported" is shown', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await button(page, 'Deck options').click();

	const download = page.waitForEvent('download');
	await button(page, 'Export deck').click();

	expect((await download).suggestedFilename()).toBe('Turkish.apkg');
	await expect(page.getByRole('status')).toHaveText('Turkish exported');
	await expect(button(page, 'Export deck')).toHaveCount(0);
	await expect(page.getByRole('status')).toHaveCount(0);
});

test('a failed export says so without technical text', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await page.route('**/api/decks/*/export', (route) =>
		route.fulfill({ status: 500, json: { error: 'failed' } })
	);
	await button(page, 'Deck options').click();
	await button(page, 'Export deck').click();

	await expect(alert(page)).toHaveText('Something went wrong. Try again.');
	await expect(page.getByRole('status')).toHaveCount(0);
});

test('a new deck needs a name and two languages of the list', async ({ page }) => {
	await join(page);
	await newDeck(page);
	await button(page, 'Create deck').click();
	await expect(alert(page)).toHaveText(EMPTY);

	await expect(field(page, 'Name')).toHaveAttribute('maxlength', '100');
	await field(page, 'Name').fill('Turkish');
	await field(page, 'Learning language').fill('Turk');
	await field(page, 'Starting language').fill(' italian ');
	await button(page, 'Create deck').click();
	await expect(alert(page)).toHaveText(EMPTY);
	await expect(field(page, 'Learning language')).toHaveValue('Turk');

	await field(page, 'Learning language').fill('turkish');
	await chooseSettings(page);
	await button(page, 'Create deck').click();
	await expect(row(page, 'Turkish')).toBeVisible();
});

test('the languages are offered in the language of the app', async ({ page }) => {
	const username = await join(page);
	await button(page, 'Account').click();
	await field(page, 'App language').selectOption({ label: 'Italiano' });
	await button(page, 'Save').click();

	await button(page, 'Nuovo mazzo').first().click();
	await field(page, 'Lingua da imparare').click();
	await expect(page.getByRole('option', { name: 'turco', exact: true })).toBeVisible();
	await field(page, 'Nome').fill(username);
	await field(page, 'Lingua da imparare').fill('Turco');
	await field(page, 'Lingua di partenza').fill('italiano');
	await field(page, 'Livello').selectOption('B1');
	await field(page, 'Dettaglio della spiegazione').selectOption({ label: 'Normale' });
	await button(page, 'Crea mazzo').click();
	await expect(row(page, username)).toBeVisible();

	await button(page, 'Nuovo mazzo').click();
	await field(page, 'Mazzo principale (facoltativo)').selectOption({ label: username });
	await expect(
		page.getByText('Studi turco da italiano, come nel mazzo principale.')
	).toBeVisible();
});

test('a new deck asks for its settings: level and detail must be chosen', async ({ page }) => {
	await join(page);
	await newDeck(page);
	await field(page, 'Name').fill('Turkish');
	await field(page, 'Learning language').fill('Turkish');
	await field(page, 'Starting language').fill('Italian');
	await expect(field(page, 'Level')).toHaveValue('');
	await expect(field(page, 'Explanation detail')).toHaveValue('');
	await expect(field(page, 'Focus on')).toHaveValue('');
	await expect(field(page, 'New cards per day')).toHaveValue('20');
	await expect(field(page, 'Reviews per day')).toHaveValue('200');

	await button(page, 'Create deck').click();
	await expect(alert(page)).toHaveText('Fill in all the fields.');

	await field(page, 'Level').selectOption('C1');
	await field(page, 'Explanation detail').selectOption({ label: 'Short' });
	await field(page, 'Focus on').fill('verbs');
	await field(page, 'New cards per day').fill('5');
	await button(page, 'Create deck').click();
	await expect(heading(page, 'Decks')).toBeVisible();

	await row(page, 'Turkish').click();
	await openMenu(page, 'Deck settings');
	await expect(field(page, 'Level')).toHaveValue('C1');
	await expect(field(page, 'Explanation detail')).toHaveValue('short');
	await expect(field(page, 'Focus on')).toHaveValue('verbs');
	await expect(field(page, 'New cards per day')).toHaveValue('5');
});

test('the settings of a deck are saved', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await openMenu(page, 'Deck settings');
	await expect(heading(page, 'Turkish settings')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();

	await expect(field(page, 'Level')).toHaveValue('B1');
	await expect(field(page, 'Focus on')).toHaveValue('');
	await expect(field(page, 'Focus on')).toHaveAttribute('maxlength', '200');
	await expect(field(page, 'Explanation detail')).toHaveValue('normal');
	await expect(field(page, 'Note for the AI')).toHaveAttribute('maxlength', '10000');
	await expect(page.getByText('0 of 10000 characters')).toBeVisible();
	await expect(field(page, 'New cards per day')).toHaveValue('20');
	await expect(field(page, 'Reviews per day')).toHaveValue('200');

	// The rest is folded away.
	await expect(field(page, 'Target retention (%)')).toBeHidden();
	await page.getByText('Additional settings').click();
	await expect(field(page, 'Target retention (%)')).toHaveValue('90');
	await expect(field(page, 'New card steps (minutes)')).toHaveValue('1, 10');
	await expect(field(page, 'After forgetting (minutes)')).toHaveValue('10');
	await expect(field(page, 'Longest interval (years)')).toHaveValue('100');

	const tip = page.getByRole('tooltip');
	await button(page, 'What is New cards per day?').click();
	await expect(tip).toHaveText('How many cards you have never seen are shown each day.');
	// It lies over the next row, so it is closed before that one is asked for.
	await page.mouse.click(200, 90);
	await expect(tip).toHaveCount(0);
	await button(page, 'What is Reviews per day?').click();
	await expect(tip).toHaveText('The most cards you repeat in one day.');
	await page.mouse.click(200, 90);
	await expect(tip).toHaveCount(0);

	// The lowest one is brought into sight: a finger cannot scroll to it while it is open.
	await button(page, 'What is Longest interval (years)?').click();
	await expect(tip).toBeInViewport({ ratio: 0.98 });
	await page.mouse.click(200, 40);
	await expect(tip).toHaveCount(0);

	await field(page, 'Level').selectOption('A2');
	await field(page, 'Focus on').fill('Suffixes');
	await field(page, 'Explanation detail').selectOption({ label: 'Detailed' });
	await field(page, 'Note for the AI').fill('Use Istanbul');
	await expect(page.getByText('12 of 10000 characters')).toBeVisible();
	await field(page, 'New card steps (minutes)').fill('2, 20');
	await field(page, 'Target retention (%)').fill('85');
	await field(page, 'New cards per day').fill('');
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(EMPTY);
	await expect(field(page, 'Focus on')).toHaveValue('Suffixes');

	await field(page, 'New cards per day').fill('5');
	await button(page, 'Save').click();
	await expect(heading(page, 'Turkish')).toBeVisible();

	await openMenu(page, 'Deck settings');
	await expect(field(page, 'Level')).toHaveValue('A2');
	await expect(field(page, 'Focus on')).toHaveValue('Suffixes');
	await expect(field(page, 'Explanation detail')).toHaveValue('detailed');
	await expect(field(page, 'Note for the AI')).toHaveValue('Use Istanbul');
	await expect(field(page, 'New cards per day')).toHaveValue('5');
	await page.getByText('Additional settings').click();
	await expect(field(page, 'New card steps (minutes)')).toHaveValue('2, 20');
	await expect(field(page, 'Target retention (%)')).toHaveValue('85');
	await button(page, 'Back to the deck').click();
	await expect(heading(page, 'Turkish')).toBeVisible();
});

test('a deck that cannot be loaded says that something went wrong', async ({ page }) => {
	await join(page);
	await page.goto('/decks/00000000-0000-0000-0000-000000000000');
	await expect(alert(page)).toHaveText('Something went wrong. Try again.');
});

test('the account button is as large as in the mockup', async ({ page }) => {
	await join(page);
	const box = await button(page, 'Account').boundingBox();
	expect(box).toMatchObject({ width: 44, height: 44 });
});

test('new card steps are split on commas and spaces only', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await openMenu(page, 'Deck settings');
	await page.getByText('Additional settings').click();
	const steps = field(page, 'New card steps (minutes)');

	await steps.fill('1m, 10');
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(EMPTY);
	await steps.fill(' , ');
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText(EMPTY);

	// A part with a point is one number, cut to a whole one like in the other fields.
	await steps.fill('1.5,  10 20,');
	await button(page, 'Save').click();
	await expect(heading(page, 'Turkish')).toBeVisible();
	await openMenu(page, 'Deck settings');
	await page.getByText('Additional settings').click();
	await expect(steps).toHaveValue('1, 10, 20');
});

test('going back after deleting a deck does not return to it', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await openMenu(page, 'Delete deck');
	await page.getByRole('dialog').getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(page.getByText('No decks yet')).toBeVisible();

	await page.goBack();
	await expect(heading(page, 'Decks')).toBeVisible();
	await expect(page).toHaveURL('/');
});

test('a deck is called what was sent, whatever is typed while it is sent', async ({ page }) => {
	await join(page);
	await create(page, 'Turkish');
	await row(page, 'Turkish').click();
	await openMenu(page, 'Rename deck');
	const dialog = page.getByRole('dialog', { name: 'Rename deck' });

	// Holds the request back until the field has changed.
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route('**/api/decks/*', async (route) => {
		if (route.request().method() === 'PATCH') await held;
		await route.continue();
	});
	await dialog.getByLabel('Deck name').fill('Verbs');
	const sent = page.waitForRequest((request) => request.method() === 'PATCH');
	await dialog.getByRole('button', { name: 'Rename', exact: true }).click();
	await sent;
	await dialog.getByLabel('Deck name').fill('Nouns');
	release();

	await expect(dialog).toHaveCount(0);
	await expect(heading(page, 'Verbs')).toBeVisible();
});
