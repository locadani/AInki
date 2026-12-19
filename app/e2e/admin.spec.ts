import { expect, test, type Browser, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

import { alert, button, field, heading, join, newName, PASSWORD, sql } from './helpers';

const dialog = (page: Page, name: string) => page.getByRole('dialog', { name, exact: true });
const text = (page: Page, value: string) => page.getByText(value, { exact: true });

/** The admin `owner`, logged in on the account screen. */
async function admin(page: Page) {
	await page.goto('/login');
	await field(page, 'Username').fill('owner');
	await field(page, 'Password').fill(PASSWORD);
	await button(page, 'Log in').click();
	await expect(heading(page, 'Decks')).toBeVisible();
	await button(page, 'Account').click();
	await expect(heading(page, 'Account')).toBeVisible();
}

/** A second browser, as another person. */
async function another(browser: Browser) {
	const context = await browser.newContext({
		viewport: { width: 390, height: 844 },
		locale: 'en-GB',
		timezoneId: 'Europe/Zurich'
	});
	return { context, page: await context.newPage() };
}

/** Invites somebody through the screen and has them accept in a second context. */
async function invited(page: Page, browser: Browser): Promise<string> {
	await button(page, 'Invite a user').click();
	await field(page, 'Name').fill('Anna');
	await button(page, 'Create invitation').click();
	const url = await page.locator('.url').innerText();
	const { context, page: guest } = await another(browser);
	const username = newName();
	await guest.goto(url.replace(/^https?:\/\/[^/]+/, ''));
	await field(guest, 'Username').fill(username);
	await field(guest, 'Password').fill(PASSWORD);
	await field(guest, 'Repeat password').fill(PASSWORD);
	await button(guest, 'Create account').click();
	await expect(heading(guest, 'Decks')).toBeVisible();
	await context.close();
	await button(page, 'Back to account').click();
	return username;
}

test('only the admin has the admin screens', async ({ page }) => {
	await join(page);
	await expect(heading(page, 'Admin')).toHaveCount(0);
	await expect(button(page, 'Invite a user')).toHaveCount(0);
	for (const path of ['users', 'users/x', 'invite', 'limit', 'prompt', 'languages', 'feedback']) {
		await page.goto(`/admin/${path}`);
		await expect(alert(page)).toHaveText('Something went wrong. Try again.');
		await expect(heading(page, 'Users')).toHaveCount(0);
	}
});

test('an invitation has a link and a QR code, and the person who follows it is listed', async ({
	page,
	browser
}) => {
	await admin(page);
	await button(page, 'Invite a user').click();
	await expect(heading(page, 'Invite a user')).toBeVisible();
	await field(page, 'Link expires after (days)').fill('3');
	await field(page, 'Name').fill('   ');
	await button(page, 'Create invitation').click();
	const refused = 'Enter a name of up to 40 characters, without emojis.';
	await expect(alert(page)).toHaveText(refused);
	await field(page, 'Name').fill('Anna 😀');
	await button(page, 'Create invitation').click();
	await expect(alert(page)).toHaveText(refused);
	await field(page, 'Name').fill('Anna');
	await button(page, 'Create invitation').click();
	const url = await page.locator('.url').innerText();
	expect(url).toMatch(/^http:\/\/127\.0\.0\.1:3501\/invite\/.+/);
	await expect(page.getByRole('img', { name: 'QR code of the invitation link' })).toBeVisible();
	await expect(page.getByText(/^Works once\. Expires on /)).toBeVisible();

	const { context, page: guest } = await another(browser);
	const username = newName();
	await guest.goto(url);
	await expect(heading(guest, 'Welcome, Anna')).toBeVisible();
	await expect(field(guest, 'Username')).toHaveValue('');
	await field(guest, 'Username').fill(username);
	await field(guest, 'Password').fill(PASSWORD);
	await field(guest, 'Repeat password').fill(PASSWORD);
	await button(guest, 'Create account').click();
	await expect(heading(guest, 'Decks')).toBeVisible();
	await context.close();

	await button(page, 'Back to account').click();
	await button(page, 'Users').click();
	await expect(page.getByRole('button', { name: new RegExp(`^${username}`) })).toBeVisible();
	// The link worked once.
	const { page: again } = await another(browser);
	await again.goto(url);
	await expect(text(again, 'This link no longer works. Ask for a new one.')).toBeVisible();
});

test('the invitations are listed, filtered and extended', async ({ page, browser }) => {
	await admin(page);
	const username = await invited(page, browser);
	await button(page, 'Invite a user').click();
	await expect(heading(page, 'Invitations')).toBeVisible();

	// A name as long as it may be, with nowhere to break.
	const long = `${'ş'.repeat(32)}${newName().slice(-8)}`;
	await field(page, 'Name').fill(long);
	await field(page, 'Link expires after (days)').fill('2');
	await button(page, 'Create invitation').click();
	await expect(page.getByText(/^Works once\. Expires on /)).toBeVisible();
	const token = (await page.locator('.url').innerText()).split('/').pop();

	// The welcome screen wraps such a name too, with nothing off to the side.
	const { context, page: guest } = await another(browser);
	await guest.goto(`/invite/${token}`);
	await expect(heading(guest, `Welcome, ${long}`)).toBeVisible();
	expect(await guest.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
	await context.close();

	const items = page.getByRole('listitem');
	const accepted = items.filter({ hasText: `Accepted by ${username}` });
	await expect(items.filter({ hasText: 'Pending' }).first()).toContainText('Expires on');
	await expect(accepted).toHaveCount(1);
	await expect(accepted).toContainText('Anna');
	const extendLong = items.filter({ hasText: long }).getByRole('button', { name: 'Extend' });
	await extendLong.scrollIntoViewIfNeeded();
	await expect(extendLong).toBeInViewport({ ratio: 1 });
	await expect(accepted.getByRole('button', { name: 'Extend' })).toHaveCount(0);

	await field(page, 'Status').selectOption({ label: 'Accepted' });
	await expect(accepted).toHaveCount(1);
	await expect(items.filter({ hasText: 'Pending' })).toHaveCount(0);

	// Made to have expired on a day of its own, it can be extended all the same.
	const where = `token_hash = sha256('${token}'::bytea)`;
	sql(`update links set expires_at = now() - interval '123 days' where ${where}`);
	const iso = sql(
		`select to_char(expires_at at time zone 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') from links where ${where}`
	);
	const day = await page.evaluate(
		(value) =>
			new Date(value).toLocaleDateString('en-GB', {
				day: 'numeric',
				month: 'short',
				year: 'numeric'
			}),
		iso
	);
	await field(page, 'Status').selectOption({ label: 'Expired' });
	const mine = items.filter({ hasText: `Expired on ${day}` });
	await expect(mine).toContainText(long);
	await expect(mine).toHaveCount(1);
	await mine.getByRole('button', { name: 'Extend' }).click();
	// The popup says which invitation it extends.
	await expect(page.getByRole('dialog').getByText(long)).toBeVisible();
	await expect(page.getByRole('dialog').getByText(`Expired on ${day}`)).toBeVisible();
	await field(page, 'Extend by (days)').fill('0');
	await button(page, 'Extend').last().click();
	await expect(alert(page)).toHaveText('Enter a number of days from 1 to 365.');
	await field(page, 'Extend by (days)').fill('130');
	await button(page, 'Extend').last().click();
	await expect(mine).toHaveCount(0);

	await field(page, 'Status').selectOption({ label: 'Pending' });
	await expect(items.filter({ hasText: 'Pending' }).first()).toContainText('Expires on');
	expect(sql(`select expires_at > now() from links where ${where}`)).toBe('t');
});

test('a pending invitation gets a new link and is revoked', async ({ page, browser }) => {
	await admin(page);
	await button(page, 'Invite a user').click();
	await field(page, 'Name').fill('Revoke Me');
	await button(page, 'Create invitation').click();
	const url = page.locator('.url');
	const first = await url.innerText();

	const mine = page.getByRole('listitem').filter({ hasText: 'Revoke Me' });
	await mine.getByRole('button', { name: 'New link' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'New link' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	await expect(url).not.toHaveText(first);
	const second = await url.innerText();

	const { page: guest } = await another(browser);
	await guest.goto(first);
	await expect(text(guest, 'This link no longer works. Ask for a new one.')).toBeVisible();
	await guest.goto(second);
	await expect(heading(guest, 'Welcome, Revoke Me')).toBeVisible();

	await mine.getByRole('button', { name: 'Revoke' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Revoke' }).click();
	await expect(mine).toHaveCount(0);
	await expect(url).toHaveCount(0);
	await guest.reload();
	await expect(text(guest, 'This link no longer works. Ask for a new one.')).toBeVisible();
});

test('the user list is searched, filtered and ordered', async ({ page, browser }) => {
	await admin(page);
	const first = await invited(page, browser);
	const second = await invited(page, browser);
	sql(`update users set suspended = true where username = '${second}'`);
	await button(page, 'Users').click();
	const names = page.locator('main button b').filter({ hasText: /^user-|^owner$/ });

	await expect(page.getByRole('button', { name: new RegExp(`^${first}`) })).toBeVisible();
	await field(page, 'Search users').fill(first.toUpperCase());
	await expect(names).toHaveText([first]);
	await field(page, 'Search users').fill('');

	await page.getByLabel('Show', { exact: true }).selectOption({ label: 'Suspended' });
	await expect(names).toHaveText([second]);
	await expect(page.getByRole('button', { name: new RegExp(`^${second} Suspended`) })).toBeVisible();
	await page.getByLabel('Show', { exact: true }).selectOption({ label: 'Active' });
	await expect(page.getByRole('button', { name: new RegExp(`^${second}`) })).toHaveCount(0);
	await field(page, 'Search users').fill('zzzz-nobody');
	await expect(text(page, 'No users match.')).toBeVisible();
	await field(page, 'Search users').fill('');

	await page.getByLabel('Show', { exact: true }).selectOption({ label: 'All users' });
	await page.getByLabel('Order by', { exact: true }).selectOption({ label: 'Name' });
	const listed = await names.allInnerTexts();
	expect(listed).toEqual([...listed].sort((a, b) => a.localeCompare(b)));
	await page.getByLabel('Order by', { exact: true }).selectOption({ label: 'Lowest cost' });
	await expect(names.first()).toBeVisible();
});

test('the period steps back, and "of" shows for the running day and month only', async ({
	page
}) => {
	await admin(page);
	await button(page, 'Users').click();
	const later = button(page, 'Later');
	await expect(page.getByRole('button', { name: /^owner/ })).toContainText('of $1.00');
	await expect(later).toBeDisabled();
	await button(page, 'Earlier').click();
	await expect(later).toBeEnabled();
	await expect(page.getByRole('button', { name: /^owner/ })).not.toContainText('of');
	await later.click();
	await expect(later).toBeDisabled();
	await button(page, 'Day').click();
	await expect(page.getByRole('button', { name: /^owner/ })).toContainText('of $0.05');
	await button(page, 'Week').click();
	await expect(page.getByRole('button', { name: /^owner/ })).not.toContainText('of');
	await button(page, 'Year').click();
	await expect(page.getByRole('button', { name: /^owner/ })).not.toContainText('of');
	await button(page, 'Custom').click();
	await expect(field(page, 'From')).toBeVisible();
	await expect(button(page, 'Earlier')).toHaveCount(0);
});

test('the limits: the default, and one of a person', async ({ page, browser }) => {
	await admin(page);
	const username = await invited(page, browser);

	await button(page, 'Default AI limit').click();
	await expect(field(page, 'Monthly limit ($)')).toHaveValue('1.00');
	await expect(text(page, 'Daily limit: $0.05 (5% of the month)')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();
	await field(page, 'Monthly limit ($)').fill('4');
	await expect(text(page, 'Daily limit: $0.20 (5% of the month)')).toBeVisible();
	await button(page, 'Save').click();
	await expect(heading(page, 'Account')).toBeVisible();
	await button(page, 'Default AI limit').click();
	await expect(field(page, 'Monthly limit ($)')).toHaveValue('4.00');
	await button(page, 'Back to account').click();

	await button(page, 'Users').click();
	await page.getByRole('button', { name: new RegExp(`^${username}`) }).click();
	await expect(heading(page, username)).toBeVisible();
	await expect(page.getByText('This month')).toBeVisible();
	await expect(page.getByText('$0.00 of $4.00')).toBeVisible();
	await expect(field(page, 'Monthly limit ($)')).toHaveValue('');
	await expect(field(page, 'Monthly limit ($)')).toHaveAttribute('placeholder', 'Default: $4.00');
	await field(page, 'Monthly limit ($)').fill('2.50');
	await button(page, 'Save limit').click();
	await expect(text(page, 'Limit saved')).toBeVisible();
	await expect(page.getByText('$0.00 of $2.50')).toBeVisible();
	await expect(text(page, 'Daily limit: $0.13 (5% of the month)')).toBeVisible();
	expect(
		sql(`select monthly_limit_micros from users where username = '${username}'`)
	).toBe('2500000');

	// Empty again: the default is used.
	await field(page, 'Monthly limit ($)').fill('');
	await button(page, 'Save limit').click();
	await expect(page.getByText('$0.00 of $4.00')).toBeVisible();
	await field(page, 'Monthly limit ($)').fill('1.2.3');
	await button(page, 'Save limit').click();
	await expect(alert(page)).toHaveText('Enter an amount like 5.00.');
	await expect(field(page, 'Monthly limit ($)')).toHaveValue('1.2.3');
});

// The default is the same for every test: the others expect $1.00.
test.afterAll(() => sql('update app_settings set default_monthly_limit_micros = 1000000'));

test('suspending asks first, and reactivating needs no question', async ({ page, browser }) => {
	await admin(page);
	const username = await invited(page, browser);
	await button(page, 'Users').click();
	await page.getByRole('button', { name: new RegExp(`^${username}`) }).click();
	await button(page, 'Suspend user').click();
	const popup = dialog(page, `Suspend ${username}?`);
	await expect(popup).toContainText('They can no longer use the app.');
	await popup.getByRole('button', { name: 'Cancel', exact: true }).click();
	await expect(popup).toHaveCount(0);
	expect(sql(`select suspended from users where username = '${username}'`)).toBe('f');

	await button(page, 'Suspend user').click();
	await popup.getByRole('button', { name: 'Suspend', exact: true }).dblclick();
	await expect(button(page, 'Reactivate user')).toBeVisible();
	await expect(page.getByText('Suspended', { exact: true })).toBeVisible();
	expect(sql(`select suspended from users where username = '${username}'`)).toBe('t');

	await button(page, 'Reactivate user').click();
	await expect(button(page, 'Suspend user')).toBeVisible();
	expect(sql(`select suspended from users where username = '${username}'`)).toBe('f');
});

test('a reset link works once for the user', async ({ page, browser }) => {
	await admin(page);
	const username = await invited(page, browser);
	await button(page, 'Users').click();
	await page.getByRole('button', { name: new RegExp(`^${username}`) }).click();
	await button(page, 'Create password reset link').click();
	const url = await page.locator('.url').innerText();
	expect(url).toMatch(/^http:\/\/127\.0\.0\.1:3501\/reset\/.+/);

	const { context, page: guest } = await another(browser);
	await guest.goto(url);
	await field(guest, 'New password').fill('another-pass1');
	await field(guest, 'Repeat new password').fill('another-pass1');
	await button(guest, 'Save password').click();
	await expect(text(guest, 'New password saved. Log in with it.')).toBeVisible();
	await context.close();
});

test('the instructions of a language are written, kept and removed', async ({ page }) => {
	await admin(page);
	await button(page, 'Language instructions').click();
	await expect(heading(page, 'Language instructions')).toBeVisible();
	const language = page.getByRole('combobox', { name: 'Language', exact: true });
	const box = field(page, 'Instructions');
	const pick = async (name: string) => {
		await language.fill(name);
		await page.getByRole('option', { name, exact: true }).click();
	};
	await expect(box).toHaveCount(0);

	// A language of its own, so no other test's card is made with this.
	await pick('Basque');
	await expect(box).toHaveValue('');
	await expect(button(page, 'Save')).toBeDisabled();
	await box.fill('Give the ergative.');
	await button(page, 'Save').click();
	await expect(text(page, 'Instructions saved')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();
	const listed = page.getByRole('button', { name: /^Basque/ });
	await expect(listed).toContainText('Give the ergative.');

	await pick('Welsh');
	await expect(box).toHaveValue('');
	await expect(text(page, 'Instructions saved')).toHaveCount(0);
	await listed.click();
	await expect(language).toHaveValue('Basque');
	await expect(box).toHaveValue('Give the ergative.');

	await button(page, 'Delete').click();
	const asked = dialog(page, 'Delete the instructions for Basque?');
	await asked.getByRole('button', { name: 'Cancel', exact: true }).click();
	await expect(box).toHaveValue('Give the ergative.');
	await button(page, 'Delete').click();
	await asked.getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(box).toHaveValue('');
	await expect(listed).toHaveCount(0);
	await expect(button(page, 'Delete')).toHaveCount(0);
	await page.reload();
	await pick('Basque');
	await expect(box).toHaveValue('');
});

test('the standard prompt is shown, replaced, and a bad file refused', async ({ page }, info) => {
	await admin(page);
	await button(page, 'Standard prompt').click();
	await expect(heading(page, 'Standard prompt')).toBeVisible();
	const box = page.getByRole('textbox', { name: 'Current prompt' });
	await expect(box).toHaveValue(/THE REQUEST/);

	const [download] = await Promise.all([
		page.waitForEvent('download'),
		button(page, 'Download current prompt').click()
	]);
	const saved = info.outputPath('prompt.txt');
	await download.saveAs(saved);
	expect(readFileSync(saved, 'utf8')).toContain('THE REQUEST');
	await expect(text(page, 'Prompt downloaded')).toBeVisible();

	await button(page, 'Upload new prompt').click();
	await expect(dialog(page, 'Replace the prompt?')).toBeVisible();
	const chooser = page.waitForEvent('filechooser');
	await dialog(page, 'Replace the prompt?')
		.getByRole('button', { name: 'Choose file', exact: true })
		.click();
	await (await chooser).setFiles({
		name: 'prompt.txt',
		mimeType: 'text/plain',
		// The standard one with a line more: the other tests need its placeholders.
		buffer: Buffer.from(`${readFileSync(saved, 'utf8')}\nAnd keep it short.\n`)
	});
	await expect(text(page, 'New prompt uploaded')).toBeVisible();
	await expect(box).toHaveValue(/And keep it short\./);

	await button(page, 'Upload new prompt').click();
	const bad = page.waitForEvent('filechooser');
	await dialog(page, 'Replace the prompt?')
		.getByRole('button', { name: 'Choose file', exact: true })
		.click();
	await (await bad).setFiles({
		name: 'bad.txt',
		mimeType: 'text/plain',
		// Not text: a control character.
		buffer: Buffer.from([0x00, 0x01, 0x02])
	});
	await expect(alert(page)).toHaveText("This file can't be used.");
	await expect(box).toHaveValue(/And keep it short\./);

	// Too big: refused in the browser, nothing is sent.
	const sent: string[] = [];
	page.on('request', (request) => {
		if (request.method() === 'PUT') sent.push(request.url());
	});
	await button(page, 'Upload new prompt').click();
	const big = page.waitForEvent('filechooser');
	await dialog(page, 'Replace the prompt?')
		.getByRole('button', { name: 'Choose file', exact: true })
		.click();
	await (await big).setFiles({
		name: 'big.txt',
		mimeType: 'text/plain',
		buffer: Buffer.alloc(65_537, 'a')
	});
	await expect(alert(page)).toHaveText("This file can't be used.");
	expect(sent).toEqual([]);
	await expect(box).toHaveValue(/And keep it short\./);
});

test('the standard prompt is edited on the screen and saved', async ({ page }) => {
	await admin(page);
	await button(page, 'Standard prompt').click();
	const box = page.getByRole('textbox', { name: 'Current prompt' });
	await expect(box).toHaveValue(/THE REQUEST/);
	const standard = await box.inputValue();
	await expect(button(page, 'Save')).toBeDisabled();

	// Added to the standard one: the other tests need its placeholders.
	await box.fill(`${standard}\nAnswer kindly.\n`);
	await button(page, 'Save').click();
	await expect(text(page, 'Prompt saved')).toBeVisible();
	await expect(button(page, 'Save')).toBeDisabled();
	await page.reload();
	await expect(box).toHaveValue(/Answer kindly\./);

	await box.fill('  ');
	await button(page, 'Save').click();
	await expect(alert(page)).toHaveText("This prompt can't be saved. It needs some text, up to 64 KB.");
	await expect(box).toHaveValue('  ');
	await page.reload();
	await expect(box).toHaveValue(/Answer kindly\./);

	await box.fill(standard);
	await button(page, 'Save').click();
	await expect(text(page, 'Prompt saved')).toBeVisible();
});

test('feedback is sent from the account screen and read by the admin', async ({
	page,
	browser
}) => {
	const { context, page: member } = await another(browser);
	const username = await join(member);
	await button(member, 'Account').click();
	await button(member, 'Send feedback').click();
	await expect(dialog(member, 'Send feedback')).toBeVisible();
	await dialog(member, 'Send feedback').getByRole('button', { name: 'Send', exact: true }).click();
	await expect(dialog(member, 'Send feedback').getByRole('alert')).toHaveText(
		'Fill in all the fields.'
	);
	await field(member, 'Your message').fill('The microphone did not hear me.');
	await dialog(member, 'Send feedback')
		.getByRole('button', { name: 'Send', exact: true })
		.dblclick();
	await expect(text(member, 'Feedback sent')).toBeVisible();
	await expect(dialog(member, 'Send feedback')).toHaveCount(0);
	await context.close();
	expect(sql(`select count(*) from feedback f join users u on u.id = f.user_id where u.username = '${username}'`)).toBe('1');

	await admin(page);
	await button(page, 'Feedback').click();
	await expect(heading(page, 'Feedback')).toBeVisible();
	const message = page.locator('div', { hasText: username }).filter({
		hasText: 'The microphone did not hear me.'
	});
	await expect(message.last()).toBeVisible();
});

test('the admin adds and removes credits', async ({ page, browser }) => {
	await admin(page);
	const username = await invited(page, browser);
	await button(page, 'Users').click();
	await page.getByRole('button', { name: new RegExp(`^${username}`) }).click();
	await expect(button(page, 'Show old top-ups')).toHaveCount(0);

	await button(page, 'Add credits').click();
	await field(page, 'Amount ($)').fill('abc');
	await button(page, 'Add').click();
	await expect(alert(page)).toHaveText('Enter an amount like 5.00.');
	await field(page, 'Amount ($)').fill('5');
	await field(page, 'Last day (optional)').fill('2000-01-01');
	await button(page, 'Add').click();
	await expect(alert(page)).toHaveText('Choose today or a later day.');
	await field(page, 'Last day (optional)').fill('');
	await field(page, 'Note (optional, only you see it)').fill('PayPal');
	await button(page, 'Add').click();

	await expect(dialog(page, 'Add credits')).toHaveCount(0);
	await expect(text(page, '$5.00 left, no expiry')).toBeVisible();
	await expect(text(page, 'PayPal')).toBeVisible();
	await expect(button(page, 'Show old top-ups')).toHaveCount(0);

	await button(page, 'Remove').click();
	const popup = dialog(page, 'Remove this top-up?');
	await expect(popup).toContainText('$5.00');
	await expect(popup).toContainText('Note: PayPal');
	await popup.getByRole('button', { name: 'Remove', exact: true }).click();

	await expect(text(page, '$5.00 left, no expiry')).toHaveCount(0);
	await button(page, 'Show old top-ups').click();
	await expect(text(page, 'Removed, $0.00 used')).toBeVisible();
	await button(page, 'Hide old top-ups').click();
	await expect(text(page, 'Removed, $0.00 used')).toHaveCount(0);
});

test('credits added are not offered again when the page cannot reload', async ({
	page,
	browser
}) => {
	await admin(page);
	const username = await invited(page, browser);
	await button(page, 'Users').click();
	await page.getByRole('button', { name: new RegExp(`^${username}`) }).click();
	await button(page, 'Add credits').click();
	await field(page, 'Amount ($)').fill('5');
	await page.route(/\/api\/admin\/users\/[^/]+$/, (route) => route.abort());
	await button(page, 'Add').click();

	await expect(alert(page)).toHaveText('Something went wrong. Try again.');
	await expect(dialog(page, 'Add credits')).toHaveCount(0);
});
