import { ApiError } from './api.ts';

/** What the server takes, in the order of what we would rather have. */
const TYPES = ['audio/webm', 'audio/mp4'];

export interface Recording {
	/** Stops and gives the sound. */
	stop(): Promise<Blob>;
	/** Stops and keeps nothing. */
	cancel(): void;
	/** The sound once the recording ends, by `stop` or by the limit; `null` when cancelled. */
	finished: Promise<Blob | null>;
}

/**
 * Starts recording the microphone and stops by itself after `maxSeconds`. The
 * microphone is let go when it ends. Nothing is kept but the returned sound.
 * Throws `mic_blocked` when the sound cannot be taken.
 */
export async function record(maxSeconds = 60): Promise<Recording> {
	let stream: MediaStream;
	try {
		stream = await navigator.mediaDevices.getUserMedia({ audio: true });
	} catch {
		throw new ApiError('mic_blocked');
	}
	const release = () => stream.getTracks().forEach((track) => track.stop());

	const type = TYPES.find((type) => globalThis.MediaRecorder?.isTypeSupported(type));
	let recorder: MediaRecorder;
	try {
		if (!type) throw new Error('no type');
		recorder = new MediaRecorder(stream, { mimeType: type });
	} catch {
		release();
		throw new ApiError('mic_blocked');
	}

	const chunks: Blob[] = [];
	let cancelled = false;
	let timer: ReturnType<typeof setTimeout>;
	const finished = new Promise<Blob | null>((resolve) => {
		recorder.ondataavailable = (event) => chunks.push(event.data);
		recorder.onstop = () => {
			clearTimeout(timer);
			release();
			resolve(cancelled ? null : new Blob(chunks, { type }));
			chunks.length = 0;
		};
	});
	const end = () => {
		if (recorder.state !== 'inactive') recorder.stop();
	};
	timer = setTimeout(end, maxSeconds * 1000);
	try {
		recorder.start();
	} catch {
		release();
		clearTimeout(timer);
		throw new ApiError('mic_blocked');
	}

	return {
		stop: async () => {
			end();
			return (await finished) as Blob;
		},
		cancel: () => {
			cancelled = true;
			end();
		},
		finished
	};
}
