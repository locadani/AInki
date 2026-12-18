import { expect, type Page } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';

export const PASSWORD = 'password123';

/** Runs SQL on the database of the tests and returns what it prints. */
export function sql(statement: string): string {
	return execFileSync(
		'docker',
		['compose', 'exec', '-T', 'db', 'psql', '-U', 'anki', '-d', 'anki_e2e', '-tAc', statement],
		{ encoding: 'utf8' }
	).trim();
}

/** A working link, as the admin will make them. No screen makes one yet. */
export function link(kind: 'invite' | 'reset', username?: string): string {
	const token = randomUUID();
	const user = username ? `(select id from users where username = '${username}')` : 'null';
	sql(
		`insert into links (token_hash, kind, user_id, expires_at)
		 values (sha256('${token}'::bytea), '${kind}', ${user}, now() + interval '1 day')`
	);
	return `/${kind}/${token}`;
}

export const newName = () => `user-${randomUUID().slice(0, 8)}`;

export const field = (page: Page, label: string) => page.getByLabel(label, { exact: true });
export const button = (page: Page, name: string) =>
	page.getByRole('button', { name, exact: true });
export const heading = (page: Page, name: string) =>
	page.getByRole('heading', { name, exact: true });
export const alert = (page: Page) => page.getByRole('alert');

/** A new account, left logged in on the decks screen. */
export async function join(page: Page): Promise<string> {
	const username = newName();
	await page.goto(link('invite'));
	await field(page, 'Username').fill(username);
	await field(page, 'Password').fill(PASSWORD);
	await field(page, 'Repeat password').fill(PASSWORD);
	await button(page, 'Create account').click();
	await expect(heading(page, 'Decks')).toBeVisible();
	return username;
}

/** The row of a deck in the list: its name, then its counts. */
export const row = (page: Page, name: string) =>
	page.getByRole('button', { name: new RegExp(`^${name} \\d`) });

// Without decks, "New deck" is both in the header and in the middle.
export const newDeck = (page: Page) => button(page, 'New deck').first().click();

/** The level and detail a new top deck cannot be made without. */
export async function chooseSettings(page: Page) {
	await field(page, 'Level').selectOption('B1');
	await field(page, 'Explanation detail').selectOption({ label: 'Normal' });
}

/** A new deck, from the list and back to it. */
export async function create(page: Page, name: string, inside?: string) {
	await newDeck(page);
	await field(page, 'Name').fill(name);
	if (inside) {
		await field(page, 'Parent deck (optional)').selectOption({ label: inside });
	} else {
		await field(page, 'Learning language').fill('Turkish');
		await field(page, 'Starting language').fill('Italian');
		await chooseSettings(page);
	}
	await button(page, 'Create deck').click();
	await expect(heading(page, 'Decks')).toBeVisible();
}

/** Changes a card by hand: the pencil, the boxes, "Done". */
export async function rewrite(page: Page, fields: Record<string, string>) {
	await button(page, 'Edit the card').click();
	for (const [label, value] of Object.entries(fields)) await field(page, label).fill(value);
	await button(page, 'Done').click();
}
