/** A call that did not succeed. `code` picks the message the user sees. */
export class ApiError extends Error {
	readonly code: string;
	/** What the server sent along with the code, such as `heard`. */
	readonly data: any;

	constructor(code: string, data: any = {}) {
		super(code);
		this.code = code;
		this.data = data;
	}
}

let loggedOut = () => {};

/** Who to tell when the server says there is no session, whatever the call was. */
export function onLoggedOut(handler: () => void): void {
	loggedOut = handler;
}

/**
 * Calls the server. Every answer of the API is JSON, so anything else, like no
 * answer at all, is the code `failed`.
 */
export async function api<T>(method: string, path: string, body?: unknown): Promise<T> {
	const request: RequestInit =
		body === undefined
			? { method }
			: body instanceof FormData || body instanceof Blob
				? // The browser adds the type, and for a form the boundary.
					{ method, body }
				: {
						method,
						headers: { 'content-type': 'application/json' },
						body: JSON.stringify(body)
					};
	let response: Response;
	let answer: any;
	try {
		response = await fetch(path, request);
		answer = await response.json();
	} catch {
		throw new ApiError('failed');
	}
	if (response.ok) return answer as T;

	const { error, ...extra } = answer ?? {};
	if (error === 'not_logged_in') loggedOut();
	throw new ApiError(typeof error === 'string' ? error : 'failed', extra);
}

/** A call whose answer is plain text. Anything but a success is an `ApiError`. */
export async function apiText(path: string): Promise<string> {
	let response: Response;
	try {
		response = await fetch(path);
		if (response.ok) return await response.text();
	} catch {
		throw new ApiError('failed');
	}
	const { error, ...extra } = (await response.json().catch(() => null)) ?? {};
	if (error === 'not_logged_in') loggedOut();
	throw new ApiError(typeof error === 'string' ? error : 'failed', extra);
}

/** A file the server sends to be saved: its bytes, and the name it gives it. */
export async function apiFile(path: string): Promise<{ blob: Blob; name: string }> {
	let response: Response;
	try {
		response = await fetch(path);
		if (response.ok) return { blob: await response.blob(), name: fileName(response) };
	} catch {
		throw new ApiError('failed');
	}
	const { error, ...extra } = (await response.json().catch(() => null)) ?? {};
	if (error === 'not_logged_in') loggedOut();
	throw new ApiError(typeof error === 'string' ? error : 'failed', extra);
}

/** The `filename*=UTF-8''...` of Content-Disposition, decoded; else `download`. */
function fileName(response: Response): string {
	const match = /filename\*=UTF-8''([^;]+)/i.exec(response.headers.get('content-disposition') ?? '');
	try {
		return match ? decodeURIComponent(match[1]) : 'download';
	} catch {
		return 'download';
	}
}
