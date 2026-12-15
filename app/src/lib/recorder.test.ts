import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from './api';
import { record } from './recorder';

/** A recorder that makes one chunk of sound when it stops. */
class FakeRecorder {
	static types: string[] = [];
	static made: FakeRecorder[] = [];
	state = 'inactive';
	mimeType: string;
	ondataavailable: ((event: { data: Blob }) => void) | null = null;
	onstop: (() => void) | null = null;

	constructor(
		readonly stream: unknown,
		options: { mimeType: string }
	) {
		this.mimeType = options.mimeType;
		FakeRecorder.made.push(this);
	}

	static isTypeSupported(type: string) {
		return FakeRecorder.types.includes(type);
	}

	start() {
		this.state = 'recording';
	}

	stop() {
		this.state = 'inactive';
		this.ondataavailable?.({ data: new Blob(['sound'], { type: this.mimeType }) });
		this.onstop?.();
	}
}

const track = { stop: vi.fn() };
const getUserMedia = vi.fn();

beforeEach(() => {
	FakeRecorder.types = ['audio/webm', 'audio/mp4'];
	FakeRecorder.made = [];
	track.stop.mockClear();
	getUserMedia.mockReset().mockResolvedValue({ getTracks: () => [track] });
	vi.stubGlobal('MediaRecorder', FakeRecorder);
	vi.stubGlobal('navigator', { mediaDevices: { getUserMedia } });
	vi.useFakeTimers();
});

afterEach(() => {
	vi.useRealTimers();
	vi.unstubAllGlobals();
});

describe('record', () => {
	it('takes audio/webm when it can, else audio/mp4', async () => {
		await record();
		expect(FakeRecorder.made[0].mimeType).toBe('audio/webm');

		FakeRecorder.types = ['audio/mp4'];
		await record();
		expect(FakeRecorder.made[1].mimeType).toBe('audio/mp4');
	});

	it('gives the sound when stopped, and lets the microphone go', async () => {
		const recording = await record();
		const blob = await recording.stop();

		expect(blob?.size).toBe(5);
		expect(blob?.type).toBe('audio/webm');
		expect(track.stop).toHaveBeenCalledOnce();
	});

	it('stops by itself at the limit', async () => {
		const recording = await record(60);
		let done = false;
		void recording.finished.then(() => (done = true));

		await vi.advanceTimersByTimeAsync(59_000);
		expect(done).toBe(false);
		await vi.advanceTimersByTimeAsync(1_000);
		expect(done).toBe(true);
		expect(((await recording.finished) as Blob).size).toBe(5);
		expect(track.stop).toHaveBeenCalledOnce();
	});

	it('keeps nothing when cancelled, and lets the microphone go', async () => {
		const recording = await record();
		recording.cancel();

		expect(await recording.finished).toBeNull();
		expect(track.stop).toHaveBeenCalledOnce();
		// Not again at the limit.
		await vi.advanceTimersByTimeAsync(61_000);
		expect(track.stop).toHaveBeenCalledOnce();
	});

	it('is mic_blocked when the permission is refused or there is no microphone', async () => {
		getUserMedia.mockRejectedValue(new DOMException('no', 'NotAllowedError'));
		await expect(record()).rejects.toEqual(new ApiError('mic_blocked'));

		vi.stubGlobal('navigator', {});
		await expect(record()).rejects.toEqual(new ApiError('mic_blocked'));
	});

	it('is mic_blocked, and lets go of the microphone, when no type can be recorded', async () => {
		FakeRecorder.types = [];
		await expect(record()).rejects.toEqual(new ApiError('mic_blocked'));
		expect(track.stop).toHaveBeenCalledOnce();
	});
});
