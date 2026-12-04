import { expect, test, type Page } from '../../helpers/remote';

// The phone's first visit through ngrok's warning page (free plan). "Visit Site" sets a cookie on the directory of the
// address, which is the root, so the board's scripts and stylesheets under /assets/ receive it. A file that came back
// as the warning page would leave the board blank. The warning is emulated by the phone entrance (helpers/phone-entrance.mjs).
// This runs in Chromium; the same visit in Safari's engine is the WebKit smoke (smoke/phone-entrance.spec.ts).
test.use({ viewport: { width: 390, height: 844 }, locale: 'en-US', timezoneId: 'UTC' });

/** The scripts and stylesheets that the page received as HTML instead of their own type. */
function warnedFiles(page: Page): string[] {
  const warned: string[] = [];
  page.on('response', (response) => {
    const kind = response.request().resourceType();
    const type = response.headers()['content-type'] ?? '';
    if ((kind === 'script' || kind === 'stylesheet') && type.includes('text/html')) warned.push(response.url());
  });
  return warned;
}

test('a direct link to the board shows the passcode after Visit Site, and its scripts and stylesheets load', async ({ page, remote }) => {
  const entrance = await remote.start({ warning: true });
  const warned = warnedFiles(page);
  await page.goto(remote.phoneUrl(entrance));
  await page.getByRole('button', { name: 'Visit Site' }).click();
  await expect(page.getByLabel('Passcode')).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  // The header logo is an image of the board's own assets: it is drawn only if the cookie reached that folder too.
  const logo = page.locator('.header__logo img');
  await expect(logo).toHaveJSProperty('complete', true);
  expect(await logo.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
  expect(warned).toEqual([]);
});

test('the bare address is the board and asks for the passcode, and its scripts and stylesheets load', async ({ page, remote }) => {
  // The bare address is the board's own page: nothing forwards to another address.
  const entrance = await remote.start({ warning: true });
  const warned = warnedFiles(page);
  await page.goto(entrance.phoneOrigin);
  await page.getByRole('button', { name: 'Visit Site' }).click();
  expect(new URL(page.url()).pathname).toBe('/');
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  await expect(page.getByRole('article')).toHaveCount(0);
  const logo = page.locator('.header__logo img');
  await expect(logo).toHaveJSProperty('complete', true);
  expect(await logo.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBeGreaterThan(0);
  expect(warned).toEqual([]);
});
