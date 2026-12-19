import { expect, test, type Page } from '@playwright/test';

import {
	PASSWORD,
	alert,
	button,
	field,
	heading,
	join,
	link,
	newName,
	sql
} from './helpers';

const DEAD_LINK = 'This link no longer works. Ask for a new one.';

async function logIn(page: Page, username: string, password = PASSWORD) {
	await field(page, 'Username').fill(username);
	await field(page, 'Password').fill(password);
	await button(page, 'Log in').click();
}

async function openAccount(page: Page) {
	await button(page, 'Account').click();
	await expect(heading(page, 'Account')).toBeVisible();
}

async function logOut(page: Page) {
	await openAccount(page);
	await button(page, 'Log out').click();
	await expect(heading(page, 'Log in')).toBeVisible();
}

test('logging in leads to the decks', async ({ page }) => {
	await page.goto('/');
	await expect(page).toHaveURL('/login');
	// Nobody was logged in here, so no session has ended.
	await expect(heading(page, 'Log in')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);

	await logIn(page, 'owner');

	await expect(page).toHaveURL('/');
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('a wrong password keeps both fields and says so', async ({ page }) => {
	await page.goto('/login');
	await logIn(page, 'owner', 'password124');

	await expect(alert(page)).toHaveText('Wrong username or password.');
	await expect(field(page, 'Username')).toHaveValue('owner');
	await expect(field(page, 'Password')).toHaveValue('password124');
});

test('accepting an invitation makes an account and logs in', async ({ page }) => {
	const taken = await join(page);
	await logOut(page);

	await page.goto(link('invite'));
	await expect(heading(page, 'Accept your invitation')).toBeVisible();
	await expect(
		page.getByText("Don't use your email address as your username or password.")
	).toBeVisible();
	await button(page, 'Create account').click();
	await expect(alert(page)).toHaveText('Fill in all the fields.');

	await field(page, 'Username').fill(taken);
	await field(page, 'Password').fill(PASSWORD);
	await field(page, 'Repeat password').fill('password124');
	await button(page, 'Create account').click();
	await expect(alert(page)).toHaveText("The passwords don't match.");

	await field(page, 'Repeat password').fill(PASSWORD);
	await field(page, 'Username').fill('someone@example.com');
	await button(page, 'Create account').click();
	await expect(alert(page)).toHaveText("Your username can't be an email address.");

	await field(page, 'Username').fill(taken);
	await button(page, 'Create account').click();
	await expect(alert(page)).toHaveText('That username is taken.');
	await expect(field(page, 'Username')).toHaveValue(taken);
	await expect(field(page, 'Password')).toHaveValue(PASSWORD);
	await expect(field(page, 'Repeat password')).toHaveValue(PASSWORD);

	// A second tap must not find the link already used by the first.
	await field(page, 'Username').fill(newName());
	await button(page, 'Create account').dblclick();
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('the password can be changed, and the new one logs in', async ({ page }) => {
	const username = await join(page);
	await openAccount(page);
	await button(page, 'Change password').click();
	const dialog = page.getByRole('dialog', { name: 'Change password' });
	const change = () => dialog.getByRole('button', { name: 'Change', exact: true }).click();

	await dialog.getByLabel('Current password').fill('password124');
	await dialog.getByLabel('New password', { exact: true }).fill('password456');
	await dialog.getByLabel('Repeat new password').fill('password457');
	await change();
	await expect(dialog.getByRole('alert')).toHaveText("The passwords don't match.");

	await dialog.getByLabel('Repeat new password').fill('password456');
	await change();
	await expect(dialog.getByRole('alert')).toHaveText('Your current password is wrong.');
	await expect(dialog.getByLabel('Current password')).toHaveValue('password124');
	await expect(dialog.getByLabel('New password', { exact: true })).toHaveValue('password456');

	await dialog.getByLabel('Current password').fill(PASSWORD);
	await change();
	await expect(dialog).toHaveCount(0);
	await expect(page.getByRole('status')).toHaveText('Password changed');

	// Cancel leaves nothing behind for the next time.
	await button(page, 'Change password').click();
	await expect(dialog.getByLabel('Current password')).toHaveValue('');
	await dialog.getByRole('button', { name: 'Cancel' }).click();

	await button(page, 'Log out').click();
	await logIn(page, username);
	await expect(alert(page)).toHaveText('Wrong username or password.');
	await logIn(page, username, 'password456');
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('logging out ends the session without calling it lost', async ({ page }) => {
	await join(page);
	await logOut(page);
	await expect(alert(page)).toHaveCount(0);

	await page.goto('/account');
	await expect(page).toHaveURL('/login');
	await expect(heading(page, 'Log in')).toBeVisible();
	await expect(alert(page)).toHaveCount(0);
});

test('a session that ended asks to log in again', async ({ page, context }) => {
	const username = await join(page);
	await context.clearCookies();
	await page.reload();

	await expect(page).toHaveURL('/login');
	await expect(alert(page)).toHaveText('Please log in again.');

	await logIn(page, username);
	await expect(heading(page, 'Decks')).toBeVisible();
});

test('a session that ends while a screen is open asks to log in again', async ({
	page,
	context
}) => {
	await join(page);
	await openAccount(page);
	await field(page, 'New day starts at').selectOption('06:00');
	await context.clearCookies();
	await button(page, 'Save').click();

	await expect(page).toHaveURL('/login');
	await expect(alert(page)).toHaveText('Please log in again.');
});

test('the account settings are saved and the language applied', async ({ page }) => {
	const username = await join(page);
	await openAccount(page);
	await expect(button(page, 'Save')).toBeDisabled();
	await expect(field(page, 'New day starts at')).toHaveValue('4');

	const tip = page.getByRole('tooltip');
	await button(page, 'What is New day starts at?').click();
	await expect(tip).toHaveText(
		'The hour when your daily new cards and reviews start again. With 04:00, studying after midnight still counts for the day before.'
	);
	// A tap elsewhere closes it.
	await page.mouse.click(200, 700);
	await expect(tip).toHaveCount(0);

	await field(page, 'New day starts at').selectOption({ label: '06:00' });
	await field(page, 'App language').selectOption({ label: 'Italiano' });
	// Nothing changes before Save.
	await expect(heading(page, 'Account')).toBeVisible();
	await button(page, 'Save').click();

	await expect(page).toHaveURL('/');
	await expect(heading(page, 'Mazzi')).toBeVisible();
	await page.reload();
	await expect(heading(page, 'Mazzi')).toBeVisible();
	await expect(page.locator('html')).toHaveAttribute('lang', 'it');
	await button(page, 'Account').click();
	await expect(field(page, 'Il nuovo giorno inizia alle')).toHaveValue('6');

	// Before logging in, the language is the browser's again.
	await button(page, 'Esci').click();
	await expect(heading(page, 'Log in')).toBeVisible();
	await logIn(page, username);
	await expect(heading(page, 'Mazzi')).toBeVisible();
});

test("the phone's time zone is sent when it has changed", async ({ page }) => {
	const username = await join(page);
	const stored = () => sql(`select time_zone from users where username = '${username}'`);
	expect(stored()).toBe('Europe/Zurich');
	sql(`update users set time_zone = 'Asia/Tokyo' where username = '${username}'`);

	await page.reload();

	await expect.poll(stored).toBe('Europe/Zurich');
});

test('a reset link sets the password without logging in', async ({ page }) => {
	const username = await join(page);
	await page.goto(link('reset', username));
	await expect(heading(page, 'Set a new password')).toBeVisible();

	await field(page, 'New password').fill('password456');
	await field(page, 'Repeat new password').fill('password45');
	await button(page, 'Save password').click();
	await expect(alert(page)).toHaveText("The passwords don't match.");
	await expect(field(page, 'New password')).toHaveValue('password456');
	await expect(field(page, 'Repeat new password')).toHaveValue('password45');

	await field(page, 'Repeat new password').fill('password456');
	await button(page, 'Save password').click();

	await expect(page).toHaveURL('/login');
	await expect(page.getByRole('status')).toHaveText('New password saved. Log in with it.');
	await expect(alert(page)).toHaveCount(0);
	await logIn(page, username, 'password456');
	await expect(heading(page, 'Decks')).toBeVisible();
});

test("a reset of someone else's password leaves this user logged in", async ({ page }) => {
	const other = await join(page);
	await logOut(page);
	const username = await join(page);
	sql(`update users set app_language = 'it' where username = '${username}'`);

	await page.goto(link('reset', other));
	await field(page, 'Nuova password').fill('password456');
	await field(page, 'Ripeti la nuova password').fill('password456');
	await button(page, 'Salva password').click();

	// The app still knows who is logged in, and so keeps their language.
	await expect(page).toHaveURL('/login');
	await expect(page.getByRole('status')).toHaveText('Nuova password salvata. Usala per accedere.');
	await expect(heading(page, 'Accedi')).toBeVisible();
	await page.goto('/');
	await expect(heading(page, 'Mazzi')).toBeVisible();
});

test('an account made whose loading fails is not an error of the form', async ({ page }) => {
	// Someone else is logged in here: their screens must not show instead.
	await join(page);
	await page.goto(link('invite'));
	await field(page, 'Username').fill(newName());
	await field(page, 'Password').fill(PASSWORD);
	await field(page, 'Repeat password').fill(PASSWORD);
	await page.route('**/api/me', (route) => route.abort());

	await button(page, 'Create account').click();

	await expect(page).toHaveURL('/');
	await expect(page.locator('main')).toHaveText('Something went wrong. Try again.');
});

test('a link that does not work shows only that', async ({ page }) => {
	const username = await join(page);
	const used = link('reset', username);
	sql(`update links set used_at = now() where user_id =
		(select id from users where username = '${username}')`);
	// A link of the other kind is no link for this screen either.
	const invite = link('invite').replace('/invite/', '/reset/');

	for (const path of ['/invite/x', '/reset/x', used, invite]) {
		await page.goto(path);
		await expect(alert(page)).toHaveText(DEAD_LINK);
		await expect(page.locator('main')).toHaveText(DEAD_LINK);
		await expect(page.locator('input, button')).toHaveCount(0);
	}
});

test('a link used while its screen was open shows only that', async ({ page }) => {
	const invite = link('invite');
	await page.goto(invite);
	await field(page, 'Username').fill(newName());
	await field(page, 'Password').fill(PASSWORD);
	await field(page, 'Repeat password').fill(PASSWORD);
	const token = invite.split('/').pop();
	sql(`update links set used_at = now() where token_hash = sha256('${token}'::bytea)`);

	await button(page, 'Create account').click();

	await expect(page.locator('main')).toHaveText(DEAD_LINK);
});

test('no connection says that something went wrong', async ({ page }) => {
	await page.goto('/login');
	await page.route('**/api/login', (route) => route.abort());
	await logIn(page, 'owner');

	await expect(alert(page)).toHaveText('Something went wrong. Try again.');
	await expect(field(page, 'Username')).toHaveValue('owner');

	await page.route('**/api/me', (route) => route.abort());
	await page.goto('/');
	await expect(page.locator('main')).toHaveText('Something went wrong. Try again.');
});

test('typed feedback outlives the session, until sent or cancelled', async ({ page, context }) => {
	const username = await join(page);
	await openAccount(page);
	await button(page, 'Send feedback').click();
	await field(page, 'Your message').fill('The microphone did not hear me.');
	await context.clearCookies();
	await page.getByRole('dialog', { name: 'Send feedback' }).getByRole('button', { name: 'Send', exact: true }).click();
	await expect(heading(page, 'Log in')).toBeVisible();
	await logIn(page, username);
	await expect(heading(page, 'Decks')).toBeVisible();

	await openAccount(page);
	await button(page, 'Send feedback').click();
	await expect(field(page, 'Your message')).toHaveValue('The microphone did not hear me.');

	// Left on purpose: nothing is kept.
	await page.getByRole('dialog', { name: 'Send feedback' }).getByRole('button', { name: 'Cancel', exact: true }).click();
	await button(page, 'Send feedback').click();
	await expect(field(page, 'Your message')).toHaveValue('');
	await field(page, 'Your message').fill('Sent text.');
	await page.getByRole('dialog', { name: 'Send feedback' }).getByRole('button', { name: 'Send', exact: true }).click();
	await expect(page.getByText('Feedback sent', { exact: true })).toBeVisible();
	await button(page, 'Send feedback').click();
	await expect(field(page, 'Your message')).toHaveValue('');
});

test('feedback emptied before the session ends does not bring older text back', async ({
	page,
	context
}) => {
	const username = await join(page);
	await openAccount(page);
	await button(page, 'Send feedback').click();
	await field(page, 'Your message').fill('Older text.');
	await field(page, 'Your message').fill('');
	await context.clearCookies();
	await page.getByRole('dialog', { name: 'Send feedback' }).getByRole('button', { name: 'Send', exact: true }).click();
	await expect(heading(page, 'Log in')).toBeVisible();
	await logIn(page, username);
	await expect(heading(page, 'Decks')).toBeVisible();

	await openAccount(page);
	await button(page, 'Send feedback').click();
	await expect(field(page, 'Your message')).toHaveValue('');
});

test('the account screen shows the allowance, and the credits when there are any', async ({
	page
}) => {
	const username = await join(page);
	// A limit of their own: another test changes the default while this one runs.
	sql(`update users set monthly_limit_micros = 1000000 where username = '${username}'`);
	await openAccount(page);
	await expect(page.getByText('$1.00 of $1.00 left', { exact: true })).toBeVisible();
	await expect(page.getByText('$0.05 of $0.05 left', { exact: true })).toBeVisible();
	await expect(button(page, 'Credit details')).toHaveCount(0);

	sql(
		`insert into topups (user_id, amount_micros, added_at, note)
		 select id, 5000000, now(), 'secret' from users where username = '${username}'`
	);
	await page.reload();

	await expect(page.getByText('$5.00', { exact: true })).toBeVisible();
	await button(page, 'Credit details').click();
	const popup = page.getByRole('dialog', { name: 'Your credits', exact: true });
	await expect(popup.getByText('No expiry', { exact: true })).toBeVisible();
	await expect(popup.getByText('secret')).toHaveCount(0);
	await button(page, 'OK').click();
	await expect(popup).toHaveCount(0);
});
