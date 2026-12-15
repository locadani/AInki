import { defineConfig } from '@playwright/test';

// Not the port of `cargo run`, so a server already running is left alone.
const url = 'http://127.0.0.1:3501';

export default defineConfig({
	testDir: 'e2e',
	reporter: 'list',
	use: {
		baseURL: url,
		// The phone of the mockups.
		viewport: { width: 390, height: 844 },
		locale: 'en-GB',
		timezoneId: 'Europe/Zurich',
		trace: 'retain-on-failure',
		// A made-up microphone that is allowed without asking.
		launchOptions: {
			args: ['--use-fake-device-for-media-stream', '--use-fake-ui-for-media-stream']
		}
	},
	webServer: {
		command: 'sh e2e/server.sh',
		url: `${url}/api/health`,
		reuseExistingServer: false,
		// The first run compiles the server.
		timeout: 600_000
	}
});
