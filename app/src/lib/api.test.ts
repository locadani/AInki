import { afterEach, describe, expect, it, vi } from 'vitest';

import { api, apiFile, apiText, ApiError } from './api';

function answerWith(response: Response | Error) {
	const fetch = vi.fn(async () => {
		if (response instanceof Error) throw response;
		return response;
	});
	vi.stubGlobal('fetch', fetch);
	return fetch;
}

async function failureOf(promise: Promise<unknown>): Promise<ApiError> {
	const error = await promise.then(
		() => expect.unreachable('the call succeeded'),
		(error: unknown) => error
	);
	expect(error).toBeInstanceOf(ApiError);
	return error as ApiError;
}

afterEach(() => vi.unstubAllGlobals());

describe('api', () => {
	it('returns the JSON of a success', async () => {
		answerWith(Response.json({ username: 'ada' }));
		expect(await api('GET', '/api/me')).toEqual({ username: 'ada' });
	});

	it('sends the body as JSON', async () => {
		const fetch = answerWith(Response.json({}));
		await api('POST', '/api/login', { username: 'ada' });
		expect(fetch).toHaveBeenCalledWith('/api/login', {
			method: 'POST',
			headers: { 'content-type': 'application/json' },
			body: '{"username":"ada"}'
		});
	});

	it('sends no body and no content type without one', async () => {
		const fetch = answerWith(Response.json({}));
		await api('GET', '/api/me');
		expect(fetch).toHaveBeenCalledWith('/api/me', { method: 'GET' });
	});

	it('throws the code of an error, with what came with it', async () => {
		answerWith(Response.json({ error: 'word_problem', heard: 'gelmek' }, { status: 422 }));
		const error = await failureOf(api('POST', '/api/x', {}));
		expect(error.code).toBe('word_problem');
		expect(error.data).toEqual({ heard: 'gelmek' });
	});

	it.each([
		['no network', new TypeError('Failed to fetch')],
		['a success that is not JSON', new Response('<html>')],
		['an error that is not JSON', new Response('Bad Gateway', { status: 502 })],
		['an error without a code', Response.json({}, { status: 500 })],
		['an error that is JSON null', Response.json(null, { status: 500 })]
	])('says "failed" on %s', async (_, response) => {
		answerWith(response);
		expect((await failureOf(api('GET', '/api/me'))).code).toBe('failed');
	});
});

describe('a file as the body', () => {
	it('is sent as it is, without a JSON type', async () => {
		const fetch = answerWith(Response.json({}));
		const file = new Blob(['Word: %s']);
		await api('PUT', '/api/admin/prompt', file);
		const [, init] = fetch.mock.calls[0] as unknown as [string, RequestInit];
		expect(init.body).toBe(file);
		expect(init.headers).toBeUndefined();
	});
});

describe('apiText', () => {
	it('returns the text of a success', async () => {
		answerWith(new Response('Word: %s'));
		expect(await apiText('/api/admin/prompt')).toBe('Word: %s');
	});

	it('turns an error answer into its code', async () => {
		answerWith(Response.json({ error: 'not_found' }, { status: 404 }));
		expect((await failureOf(apiText('/api/admin/prompt'))).code).toBe('not_found');
	});

	it('is `failed` when nothing answers', async () => {
		answerWith(new TypeError('offline'));
		expect((await failureOf(apiText('/api/admin/prompt'))).code).toBe('failed');
	});
});

describe('apiFile', () => {
	it('returns the bytes and the name the server gives', async () => {
		answerWith(
			new Response('zip', {
				headers: { 'content-disposition': "attachment; filename*=UTF-8''T%C3%BCrk%C3%A7e_1.apkg" }
			})
		);
		const { blob, name } = await apiFile('/api/decks/1/export');
		expect(name).toBe('Türkçe_1.apkg');
		expect(await blob.text()).toBe('zip');
	});

	it('makes up a name when the server gives none', async () => {
		answerWith(new Response('zip'));
		expect((await apiFile('/x')).name).toBe('download');
	});

	it('turns the error code of a refusal into an ApiError', async () => {
		answerWith(Response.json({ error: 'not_found' }, { status: 404 }));
		expect((await failureOf(apiFile('/x'))).code).toBe('not_found');
	});

	it('is `failed` without an answer', async () => {
		answerWith(new Error('offline'));
		expect((await failureOf(apiFile('/x'))).code).toBe('failed');
	});
});
