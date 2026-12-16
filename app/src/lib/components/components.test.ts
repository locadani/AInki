import { fireEvent, render, screen } from '@testing-library/svelte';
import { flushSync } from 'svelte';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';

import { setLanguage } from '#lib/i18n/index.ts';

import Button from './Button.svelte';
import DeckRow from './DeckRow.svelte';
import Dialog from './Dialog.svelte';
import Combobox from './Combobox.svelte';
import Field from './Field.svelte';
import Notice from './Notice.svelte';
import QrCode from './QrCode.svelte';
import SaveButton from './SaveButton.svelte';
import ScreenHeader from './ScreenHeader.svelte';
import Select from './Select.svelte';
import SettingRow from './SettingRow.svelte';
import ShareLink from './ShareLink.svelte';
import ErrorPage from '../../routes/+error.svelte';

const button = (name: string) => screen.getByRole<HTMLButtonElement>('button', { name });

afterEach(() => {
	setLanguage('en');
	vi.unstubAllGlobals();
});

describe('Button', () => {
	it('calls onpress', async () => {
		const onpress = vi.fn();
		render(Button, { label: 'Study', onpress });
		await fireEvent.click(button('Study'));
		expect(onpress).toHaveBeenCalledOnce();
	});

	it('shows only an icon when it has one, and keeps its name', () => {
		render(Button, { label: 'Delete card', icon: 'trash', onpress: () => {} });
		expect(button('Delete card').textContent?.trim()).toBe('');
		expect(button('Delete card').querySelector('svg')).not.toBeNull();
	});
});

describe('SaveButton', () => {
	const saved = { dayStart: 4, language: 'en' };

	it('is disabled until one field differs from what is saved', async () => {
		const onsave = vi.fn();
		const view = render(SaveButton, { current: { ...saved }, saved, onsave });
		expect(button('Save').disabled).toBe(true);

		await view.rerender({ current: { ...saved, dayStart: 5 } });
		expect(button('Save').disabled).toBe(false);
		await fireEvent.click(button('Save'));
		expect(onsave).toHaveBeenCalledOnce();

		await view.rerender({ current: { ...saved } });
		expect(button('Save').disabled).toBe(true);
	});

	it('takes another label', () => {
		render(SaveButton, { current: 1, saved: 1, onsave: () => {}, label: 'Save limit' });
		expect(button('Save limit').disabled).toBe(true);
	});

	it('follows the chosen language', () => {
		render(SaveButton, { current: 1, saved: 2, onsave: () => {} });
		setLanguage('de');
		flushSync();
		expect(button('Speichern').disabled).toBe(false);
	});
});

describe('ScreenHeader', () => {
	it('has a back button and no menu unless asked', async () => {
		const onback = vi.fn();
		render(ScreenHeader, { title: 'New deck', backLabel: 'Back to decks', onback });
		await fireEvent.click(button('Back to decks'));
		expect(onback).toHaveBeenCalledOnce();
		expect(screen.queryByRole('button', { name: 'Deck options' })).toBeNull();
	});

	it('opens the menu', async () => {
		const onmenu = vi.fn();
		render(ScreenHeader, { title: 'Turkish', backLabel: 'Back', onback: () => {}, onmenu });
		await fireEvent.click(button('Deck options'));
		expect(onmenu).toHaveBeenCalledOnce();
	});
});

describe('Field', () => {
	it('passes its limits on to the input', () => {
		render(Field, { label: 'Username', maxlength: 40, autocomplete: 'username' });
		const input = screen.getByLabelText<HTMLInputElement>('Username');
		expect(input.maxLength).toBe(40);
		expect(input.getAttribute('autocomplete')).toBe('username');
		expect(input.type).toBe('text');
	});

	it('passes what is typed back to the screen', async () => {
		let typed = '';
		render(Field, {
			label: 'Name',
			get value() {
				return typed;
			},
			set value(next: string) {
				typed = next;
			}
		});
		await fireEvent.input(screen.getByLabelText('Name'), { target: { value: 'Verbs' } });
		expect(typed).toBe('Verbs');
	});

	it('is a text area with rows and a hint when asked', () => {
		render(Field, { label: 'Note', type: 'textarea', rows: 7, maxlength: 200, hint: 'Short' });
		const area = screen.getByLabelText<HTMLTextAreaElement>('Note');
		expect(area.tagName).toBe('TEXTAREA');
		expect(area.rows).toBe(7);
		expect(area.maxLength).toBe(200);
		expect(screen.getByText('Short')).toBeTruthy();
	});

	it('shows no visible label when it is hidden', () => {
		render(Field, { label: 'Search cards', hideLabel: true, type: 'search' });
		expect(screen.getByLabelText('Search cards')).toBeTruthy();
		expect(screen.queryByText('Search cards')).toBeNull();
	});

	it('asks for a number keyboard without becoming a number input', () => {
		render(Field, { label: 'Days', type: 'numeric' });
		const input = screen.getByLabelText<HTMLInputElement>('Days');
		expect(input.type).toBe('text');
		expect(input.inputMode).toBe('numeric');
	});
});

describe('Select', () => {
	it('offers its options and passes the choice back', async () => {
		let chosen = 'en';
		render(Select, {
			label: 'App language',
			options: [
				{ value: 'en', label: 'English' },
				{ value: 'it', label: 'Italiano' }
			],
			get value() {
				return chosen;
			},
			set value(next: string) {
				chosen = next;
			}
		});
		const select = screen.getByLabelText<HTMLSelectElement>('App language');
		expect(select.value).toBe('en');
		await fireEvent.change(select, { target: { value: 'it' } });
		expect(chosen).toBe('it');
	});
});

describe('Combobox', () => {
	const options = ['Italian', 'Turkish', 'Turkmen'];
	const names = () => screen.queryAllByRole('option').map((one) => one.textContent?.trim());

	// jsdom does not scroll.
	beforeAll(() => {
		Element.prototype.scrollIntoView = () => {};
	});

	it('narrows the choices as it is typed and fills the box with the one picked', async () => {
		render(Combobox, { label: 'Language', options });
		const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Language' });
		await fireEvent.focus(box);
		expect(names()).toEqual(['Italian', 'Turkish', 'Turkmen']);

		await fireEvent.input(box, { target: { value: 'turk' } });
		expect(names()).toEqual(['Turkish', 'Turkmen']);

		await fireEvent.click(screen.getByRole('option', { name: 'Turkmen' }));
		expect(box.value).toBe('Turkmen');
		expect(names()).toEqual([]);
	});

	it('is moved with the arrow keys, chosen with Enter and closed with Escape', async () => {
		render(Combobox, { label: 'Language', options });
		const box = screen.getByRole<HTMLInputElement>('combobox', { name: 'Language' });
		await fireEvent.focus(box);
		await fireEvent.keyDown(box, { key: 'ArrowDown' });
		await fireEvent.keyDown(box, { key: 'ArrowDown' });
		await fireEvent.keyDown(box, { key: 'Enter' });
		expect(box.value).toBe('Turkish');

		await fireEvent.click(box);
		expect(names()).toHaveLength(3);
		await fireEvent.keyDown(box, { key: 'Escape' });
		expect(names()).toEqual([]);
	});
});

describe('Dialog', () => {
	it('shows its texts, its rows, the error and both buttons', async () => {
		const oncancel = vi.fn();
		const onconfirm = vi.fn();
		render(Dialog, {
			title: 'Delete deck?',
			headline: 'Turkish',
			sub: '3 cards',
			text: 'This cannot be undone.',
			rows: [{ label: 'Used today', value: '$0.05' }],
			error: 'Something went wrong. Try again.',
			cancelLabel: 'Cancel',
			oncancel,
			confirmLabel: 'Delete',
			onconfirm,
			danger: true
		});
		expect(screen.getByRole('dialog', { name: 'Delete deck?' })).toBeTruthy();
		for (const text of ['Turkish', '3 cards', 'This cannot be undone.', 'Used today', '$0.05']) {
			expect(screen.getByText(text)).toBeTruthy();
		}
		expect(screen.getByRole('alert').textContent).toBe('Something went wrong. Try again.');
		await fireEvent.click(button('Cancel'));
		await fireEvent.click(button('Delete'));
		expect(oncancel).toHaveBeenCalledOnce();
		expect(onconfirm).toHaveBeenCalledOnce();
	});

	it('has only the buttons it is given a label for', () => {
		render(Dialog, { title: 'Nothing to study', confirmLabel: 'OK', onconfirm: () => {} });
		expect(screen.getAllByRole('button')).toHaveLength(1);
		expect(screen.queryByRole('alert')).toBeNull();
	});
});

describe('Notice', () => {
	it.each([
		['success', 'status'],
		['toast', 'status'],
		['error', 'alert']
	] as const)('of kind %s is announced as %s', (kind, role) => {
		render(Notice, { text: 'Saved', kind });
		expect(screen.getByRole(role).textContent).toBe('Saved');
	});
});

describe('SettingRow', () => {
	it('shows the explanation when open, and asks to toggle it', async () => {
		const ontip = vi.fn();
		const props = { label: 'Reviews per day', value: '200', tip: 'The most.', open: false, ontip };
		const view = render(SettingRow, props);
		expect(screen.queryByRole('tooltip')).toBeNull();
		await fireEvent.click(button('What is Reviews per day?'));
		expect(ontip).toHaveBeenCalledOnce();

		await view.rerender({ open: true });
		expect(screen.getByRole('tooltip').textContent).toBe('The most.');
	});

	it('passes what is typed back to the screen', async () => {
		let typed = '20';
		render(SettingRow, {
			label: 'New cards per day',
			tip: '',
			open: false,
			ontip: () => {},
			get value() {
				return typed;
			},
			set value(next: string) {
				typed = next;
			}
		});
		const input = screen.getByLabelText('New cards per day');
		await fireEvent.input(input, { target: { value: '30' } });
		expect(typed).toBe('30');
	});
});

describe('ShareLink', () => {
	const url = 'https://example.com/invite/abc';

	it('copies the link and says so', async () => {
		const writeText = vi.fn(async () => {});
		vi.stubGlobal('navigator', { clipboard: { writeText } });
		render(ShareLink, { url, note: 'Works once.' });
		await fireEvent.click(button('Copy link'));
		expect(writeText).toHaveBeenCalledWith(url);
		expect(await screen.findByRole('button', { name: 'Copied' })).toBeTruthy();
		expect(screen.getByText(url)).toBeTruthy();
		expect(screen.getByText('Works once.')).toBeTruthy();
	});

	it('does not say "Copied" when copying is refused', async () => {
		const writeText = vi.fn(async () => {
			throw new Error('denied');
		});
		vi.stubGlobal('navigator', { clipboard: { writeText } });
		render(ShareLink, { url });
		await fireEvent.click(button('Copy link'));
		expect(writeText).toHaveBeenCalledOnce();
		expect(button('Copy link')).toBeTruthy();
	});

	it('hands the link to the phone to send', async () => {
		const share = vi.fn(async () => {});
		vi.stubGlobal('navigator', { share });
		render(ShareLink, { url });
		await fireEvent.click(button('Send'));
		expect(share).toHaveBeenCalledWith({ url });
	});
});

describe('DeckRow', () => {
	const row = {
		name: 'Turkish',
		level: 0,
		hasChildren: true,
		expanded: false,
		counts: { new: 7, learn: 2, due: 31 },
		ontoggle: vi.fn(),
		onopen: vi.fn(),
		onadd: vi.fn()
	};

	it('shows the name and counts, and reports each tap', async () => {
		render(DeckRow, row);
		const open = screen.getByRole('button', { name: /^Turkish/ });
		expect(open.textContent?.replace(/\s+/g, ' ')).toMatch(/7 ?new ?2 ?learn ?31 ?due/);
		await fireEvent.click(open);
		await fireEvent.click(button('Show decks inside Turkish'));
		await fireEvent.click(button('Add a card to Turkish with AI'));
		expect(row.onopen).toHaveBeenCalledOnce();
		expect(row.ontoggle).toHaveBeenCalledOnce();
		expect(row.onadd).toHaveBeenCalledOnce();
		expect(button('Show decks inside Turkish').getAttribute('aria-expanded')).toBe('false');
	});

	it('has no chevron without decks inside', () => {
		render(DeckRow, { ...row, hasChildren: false });
		expect(screen.queryByRole('button', { name: /Show decks inside/ })).toBeNull();
	});
});

describe('the error page', () => {
	it('shows a message without technical text', () => {
		render(ErrorPage);
		expect(screen.getByRole('alert').textContent).toBe('Something went wrong. Try again.');
		expect(document.body.textContent?.trim()).toBe('Something went wrong. Try again.');
	});
});

describe('QrCode', () => {
	it('draws the code itself, with a name for those who cannot see it', () => {
		render(QrCode, { value: 'https://example.com/invite/abc', label: 'QR code of the link' });
		const picture = screen.getByRole('img', { name: 'QR code of the link' });
		expect(picture.tagName.toLowerCase()).toBe('svg');
		expect(picture.querySelector('path')?.getAttribute('d')).toMatch(/^M\d+ \d+h\d+v1h-\d+z/);
		expect(document.querySelector('img')).toBeNull();
	});

	it('draws another code for another text', () => {
		const { unmount } = render(QrCode, { value: 'one', label: 'code' });
		const first = screen.getByRole('img').querySelector('path')?.getAttribute('d');
		unmount();
		render(QrCode, { value: 'another text altogether', label: 'code' });
		expect(screen.getByRole('img').querySelector('path')?.getAttribute('d')).not.toBe(first);
	});
});
