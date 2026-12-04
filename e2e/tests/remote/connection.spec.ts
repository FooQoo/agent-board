import { readFileSync } from 'node:fs';
import path from 'node:path';
import { repoRoot } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';
import type { Locator, Page } from '../../helpers/remote';
import { openHeaderItem } from '../../helpers/ui';

// The PC side of the remote connection: the settings dialog hands over to the connection dialog, the connected view
// shows the QR code and the passcode, the QR code and the copied URL are the same address, and Reset token and Pause
// connection lead back to the setup. The tunnel is a fake one that opens without any network, so "connected" here proves
// what the PC dialog shows and does, not a real ngrok connection. The page is the backend's own PC entrance on loopback.
// Each test has an entrance and a data area of its own.
test.use({ viewport: { width: 1280, height: 900 }, locale: 'en-US', timezoneId: 'UTC' });

const jsQrSource = readFileSync(path.join(repoRoot, 'web', 'node_modules', 'jsqr', 'dist', 'jsQR.js'), 'utf8');

async function openConnection(page: Page): Promise<Locator> {
  await openHeaderItem(page, 'Settings');
  await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
  await page.getByRole('button', { name: 'Connection settings' }).click();
  // The settings dialog closes first: only the connection dialog is on the screen.
  await expect(page.getByRole('dialog')).toHaveCount(1);
  const dialog = page.getByRole('dialog', { name: 'Remote connection' });
  await expect(dialog).toBeVisible();
  return dialog;
}

/** The clipboard is replaced by a record of what the page writes to it. */
async function recordCopies(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: async (text: string) => {
          (window as unknown as { __copied?: string }).__copied = text;
        },
      },
    });
  });
}

const copied = (page: Page) => page.evaluate(() => (window as unknown as { __copied?: string }).__copied ?? null);

/** Reads the QR image in the page: the picture is drawn on a white ground, then decoded, as a phone camera would. */
async function decodeQr(page: Page, image: Locator): Promise<string | null> {
  const src = await image.getAttribute('src');
  expect(src).toMatch(/^data:image\/svg\+xml/);
  await page.evaluate(jsQrSource);
  return page.evaluate(async (dataUrl: string) => {
    const picture = new Image(360, 360);
    picture.src = dataUrl;
    await picture.decode();
    const canvas = document.createElement('canvas');
    canvas.width = 440;
    canvas.height = 440;
    const context = canvas.getContext('2d');
    if (!context) return null;
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, 440, 440);
    context.drawImage(picture, 40, 40, 360, 360);
    const pixels = context.getImageData(0, 0, 440, 440);
    const jsQR = (window as unknown as {
      jsQR: (data: Uint8ClampedArray, width: number, height: number) => { data: string } | null;
    }).jsQR;
    return jsQR(pixels.data, pixels.width, pixels.height)?.data ?? null;
  }, src ?? '');
}

test('the settings dialog closes and the connected dialog shows the QR code and the passcode', async ({ page, remote }) => {
  const entrance = await remote.start();
  // The QR code and the copied URL name the selected project, so the board opens on one.
  await page.goto(`${entrance.pcOrigin}/?project=${remote.project}`);
  const dialog = await openConnection(page);
  await expect(dialog.getByText('Accepting connections')).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'Scan the QR code' })).toBeVisible();
  await expect(dialog.getByRole('img', { name: 'QR code for the phone URL' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  await expect(dialog.getByTestId('passcode')).toHaveText(entrance.passcode);
  await expect(dialog.getByText('Do not share the URL or the passcode with others.')).toBeVisible();
  // Neither a domain field nor the old advanced settings exist.
  await expect(dialog.getByLabel(/domain/i)).toHaveCount(0);
  await expect(dialog.getByText(/advanced|Protected by a passcode/i)).toHaveCount(0);
  // The copy action is on.
  await expect(dialog.getByRole('button', { name: 'Copy URL' })).toBeEnabled();
});

test('the QR code and the copied URL are the same address, with the selected project', async ({ page, remote }) => {
  const entrance = await remote.start();
  await recordCopies(page);
  await page.goto(`${entrance.pcOrigin}/?project=${remote.project}`);
  const dialog = await openConnection(page);
  await expect(dialog.getByTestId('passcode')).toHaveText(entrance.passcode);
  const qr = dialog.getByRole('img', { name: 'QR code for the phone URL' });
  await expect(qr).toBeVisible();
  const encoded = await decodeQr(page, qr);
  expect(encoded).not.toBeNull();

  await dialog.getByRole('button', { name: 'Copy URL' }).click();
  await expect.poll(() => copied(page)).toBe(encoded);

  // The address is the public origin the connection reports, the board's root and the project.
  const status = (await (await page.request.get(`${entrance.pcOrigin}/api/monitor-connections`)).json()) as { url: string };
  const address = new URL(encoded ?? '');
  expect(address.origin).toBe(new URL(status.url).origin);
  expect(address.pathname).toBe('/');
  expect(address.search).toBe(`?project=${remote.project}`);
});

test('without a selected project there is no QR code and the copy is off', async ({ page, remote }) => {
  const entrance = await remote.start();
  await recordCopies(page);
  // An empty project query: the board has no project selected.
  await page.goto(`${entrance.pcOrigin}/?project=`);
  const dialog = await openConnection(page);
  await expect(dialog.getByText('Accepting connections')).toBeVisible();
  await expect(dialog.getByTestId('project-needed')).toHaveText('Select a project on the board to show its QR code and URL.');
  await expect(dialog.getByRole('img', { name: 'QR code for the phone URL' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Copy URL' })).toBeDisabled();
  // The passcode of the running connection is still shown.
  await expect(dialog.getByTestId('passcode')).toHaveText(entrance.passcode);
  expect(await copied(page)).toBeNull();
});

test('Reset token shows the setup without stopping, and closing the dialog keeps the connection', async ({ page, remote }) => {
  const entrance = await remote.start();
  const status = async () =>
    ((await (await page.request.get(`${entrance.pcOrigin}/api/monitor-connections`)).json()) as { status: string }).status;
  await page.goto(`${entrance.pcOrigin}/`);
  const dialog = await openConnection(page);
  await dialog.getByRole('button', { name: 'Reset token' }).click();
  await expect(dialog.getByText('Not connected')).toBeVisible();
  await expect(dialog.getByLabel('ngrok auth token')).toBeVisible();
  await expect(dialog.getByRole('link', { name: 'Open the token page' })).toHaveAttribute('target', '_blank');
  expect(await status()).toBe('ready');
  // Closing the dialog returns directly to the board without reopening Settings, leaves the connection on, and returns
  // focus to the menu button.
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(await status()).toBe('ready');
  await expect(page.getByRole('button', { name: 'Menu' })).toBeFocused();
  await openConnection(page);
  await expect(page.getByRole('dialog', { name: 'Remote connection' }).getByText('Accepting connections')).toBeVisible();
});

test('Pause connection returns to the setup, and Save and connect connects again with the saved token', async ({ page, remote }) => {
  const entrance = await remote.start();
  const status = async () =>
    ((await (await page.request.get(`${entrance.pcOrigin}/api/monitor-connections`)).json()) as { status: string }).status;
  await page.goto(`${entrance.pcOrigin}/`);
  const dialog = await openConnection(page);
  await dialog.getByRole('button', { name: 'Pause connection' }).click();
  await expect(dialog.getByText('Not connected')).toBeVisible();
  await expect(dialog.getByLabel('ngrok auth token')).toBeVisible();
  await expect(dialog.getByTestId('passcode')).toHaveCount(0);
  expect(await status()).toBe('disabled');
  // The token of the environment is enough: an empty field connects again, with a passcode of its own.
  await dialog.getByRole('button', { name: 'Save and connect' }).click();
  await expect(dialog.getByText('Accepting connections')).toBeVisible();
  await expect(dialog.getByTestId('passcode')).toHaveText(/^\d{4}$/);
  expect(await status()).toBe('ready');
});
