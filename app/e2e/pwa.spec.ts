import { expect, test } from '@playwright/test';

test('the app can be installed: a manifest with icons that load', async ({ page, request }) => {
	await page.goto('/login');
	const href = await page.locator('link[rel="manifest"]').getAttribute('href');
	expect(href).toBe('/manifest.webmanifest');

	const response = await request.get(href!);
	expect(response.status()).toBe(200);
	expect(response.headers()['content-type']).toMatch(/json/);
	const manifest = await response.json();
	expect(manifest).toMatchObject({
		name: 'AInki',
		start_url: '/',
		display: 'standalone'
	});

	const sizes = manifest.icons.map((icon: { sizes: string }) => icon.sizes);
	expect(sizes).toContain('192x192');
	expect(sizes).toContain('512x512');
	expect(manifest.icons.map((icon: { purpose: string }) => icon.purpose)).toContain('maskable');
	for (const icon of manifest.icons) {
		const image = await request.get(icon.src);
		expect(image.status(), icon.src).toBe(200);
		expect(image.headers()['content-type'], icon.src).toBe('image/png');
	}

	await expect(page.locator('meta[name="theme-color"]')).toHaveAttribute('content', '#f3f5f8');
	const touch = await page.locator('link[rel="apple-touch-icon"]').getAttribute('href');
	expect((await request.get(touch!)).status()).toBe(200);
});
