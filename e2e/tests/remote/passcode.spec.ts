import { expect, request as playwrightRequest, test } from '../../helpers/remote';

// The board's phone screen through the Tailscale entrance: the dedicated loopback backend behind a stand-in that
// names the public Host (helpers/phone-entrance.mjs). The phone has to enter the 4-digit passcode of the run before
// anything is read. How Tailscale really forwards a request is NOT exercised here; it stays with the real-device
// check. No connection to Tailscale is made. Each test has an entrance and a data area of its own.
test.use({ viewport: { width: 375, height: 812 }, locale: 'en-US', timezoneId: 'UTC' });

// A card of the sample board that the phone shows on its first lane (Doing).
const card = /Implement task moves/;

test('the phone shows no board until the passcode is entered, and a wrong one opens nothing', async ({ page, remote }) => {
  const entrance = await remote.start();
  const wrongCode = entrance.passcode === '0000' ? '0001' : '0000';
  const dataRequests: string[] = [];
  page.on('request', (request) => {
    const url = new URL(request.url());
    if (/\/api\/(projects|events)/.test(url.pathname)) dataRequests.push(url.pathname);
  });
  await page.goto(remote.phoneUrl(entrance));
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  const field = page.getByLabel('Passcode');
  const connect = page.getByRole('button', { name: 'Connect' });
  await expect(field).toHaveAttribute('inputmode', 'numeric');
  await expect(connect).toBeDisabled();
  // Only digits are taken, four at most.
  await field.fill('12ab3456');
  await expect(field).toHaveValue('1234');
  // Nothing of the board is on the page, and nothing has asked for it.
  await expect(page.getByRole('article')).toHaveCount(0);
  expect(dataRequests).toEqual([]);

  // A wrong passcode is refused without saying how many tries are left.
  await field.fill(wrongCode);
  await connect.click();
  await expect(page.getByRole('alert')).toContainText('The passcode was not accepted');
  await expect(page.getByRole('alert')).not.toContainText(/\d+ (tries|attempts)/);
  await expect(page.getByRole('article')).toHaveCount(0);
  expect(dataRequests).toEqual([]);
  expect((await page.context().cookies()).filter((cookie) => cookie.name === 'agboard_remote_session')).toEqual([]);

  // The right one opens the board, with the session cookie for the whole origin.
  await field.fill(entrance.passcode);
  await connect.click();
  await expect(page.getByRole('status')).toContainText('Connected');
  await expect(page.getByRole('article', { name: card })).toBeVisible();
  const session = (await page.context().cookies()).find((cookie) => cookie.name === 'agboard_remote_session');
  expect(session).toMatchObject({ httpOnly: true, secure: true, sameSite: 'Lax', path: '/' });

  // Coming back with the cookie goes straight to the board.
  await page.reload();
  await expect(page.getByRole('article', { name: card })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toHaveCount(0);
});

test('five wrong passcodes close the run, even to the right one, until the connection starts again', async ({ page, remote }) => {
  const entrance = await remote.start();
  const wrongCode = entrance.passcode === '0000' ? '0001' : '0000';
  await page.goto(remote.phoneUrl(entrance));
  const field = page.getByLabel('Passcode');
  const connect = page.getByRole('button', { name: 'Connect' });
  for (let attempt = 0; attempt < 5; attempt += 1) {
    await field.fill(wrongCode);
    await connect.click();
    await expect(page.getByRole('alert')).toContainText('The passcode was not accepted');
  }
  // The right passcode now gets the same closed door, and the form closes.
  await field.fill(entrance.passcode);
  await connect.click();
  await expect(page.getByRole('alert')).toContainText('Too many wrong passcodes');
  await expect(field).toBeDisabled();
  await expect(connect).toBeDisabled();
  await expect(page.getByRole('article')).toHaveCount(0);
  expect((await page.context().cookies()).filter((cookie) => cookie.name === 'agboard_remote_session')).toEqual([]);

  // Reloading does not help; starting the connection again does.
  await page.reload();
  await field.fill(entrance.passcode);
  await connect.click();
  await expect(page.getByRole('alert')).toContainText('Too many wrong passcodes');
  await entrance.rotate();
  await page.reload();
  await entrance.unlockPage(page);
  await expect(page.getByRole('article', { name: card })).toBeVisible();
});

test('nothing is read or written without a session', async ({ remote }) => {
  const entrance = await remote.start();
  const bare = await playwrightRequest.newContext();
  const base = `${entrance.phoneOrigin}/api`;
  for (const path of [`/projects/${remote.project}/summary`, `/projects/${remote.project}/tasks/12/detail`, '/events', '/remote/session', '/lamp/sessions']) {
    const response = await bare.get(`${base}${path}`);
    expect(response.status(), path).toBe(401);
    expect((await response.json()).error?.code ?? (await response.json()).code).toBe('session_required');
    expect(response.headers()['set-cookie']).toBeUndefined();
  }
  const forged = await bare.post(`${base}/projects/${remote.project}/tasks/14/move`, {
    headers: { Cookie: `agboard_remote_session=${'0'.repeat(64)}`, 'X-Agboard-Csrf': '0'.repeat(64) },
    data: { taskStatus: 'doing', fromStatus: 'todo' },
  });
  expect(forged.status()).toBe(401);
  await bare.dispose();
});

test('a replaced tunnel needs a new passcode only from an unregistered browser', async ({ page, remote }) => {
  const entrance = await remote.start();
  const base = `${entrance.phoneOrigin}/api`;
  // A real session reads; after the tunnel is replaced the same cookie reads nothing.
  await entrance.open(page, remote.phoneUrl(entrance));
  await expect(page.getByRole('article', { name: card })).toBeVisible();
  const session = (await page.context().cookies()).find((cookie) => cookie.name === 'agboard_remote_session');
  expect(session).toBeDefined();
  const old = await playwrightRequest.newContext({ extraHTTPHeaders: { Cookie: `agboard_remote_session=${session!.value}` } });
  expect((await old.get(`${base}/projects/${remote.project}/summary`)).status()).toBe(200);
  await entrance.rotate();
  expect((await old.get(`${base}/projects/${remote.project}/summary`)).status()).toBe(401);
  await old.dispose();

  // A browser that was never registered has to enter the passcode of the new run.
  const stranger = await page.context().browser()!.newContext({ viewport: { width: 375, height: 812 } });
  const strangerPage = await stranger.newPage();
  await strangerPage.goto(remote.phoneUrl(entrance));
  await expect(strangerPage.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  await expect(strangerPage.getByRole('article')).toHaveCount(0);
  await entrance.unlockPage(strangerPage);
  await expect(strangerPage.getByRole('article', { name: card })).toBeVisible();
  await stranger.close();

  // The first page entered the passcode earlier, so its device is registered: it comes back to the new run by itself,
  // without the passcode.
  await page.goto(remote.phoneUrl(entrance));
  await expect(page.getByRole('article', { name: card })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toHaveCount(0);
});

test('with the tunnel stopped, the phone can read nothing', async ({ page, remote }) => {
  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  await expect(page.getByRole('article', { name: card })).toBeVisible();
  await entrance.stopTunnel();
  const closed = await page.goto(remote.phoneUrl(entrance));
  expect(closed?.status()).toBeGreaterThanOrEqual(500);
  await expect(page.getByRole('article')).toHaveCount(0);
});
