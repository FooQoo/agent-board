import { phoneBar } from '../../helpers/board-ui';
import { cliOk, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';

// The phone entrance in Safari's engine (the `webkit-iphone` project runs only this spec, on an iPhone 13): the
// passcode, the board, the Lamp screen, and a result's deep link, in one ordered flow. WebKit handles cookies,
// stylesheets and module scripts differently from Chromium, so a regression there shows only here. The same steps are
// covered one by one in Chromium by remote/ and phone/; the Chromium project does not run this spec. The entrance is
// emulated by helpers/phone-entrance.mjs (its session cookie loses `Secure`, which WebKit refuses over http though the
// real entrance is https), and the data area is the sample board of the suite.
test.use({ locale: 'en-US', timezoneId: 'UTC' });

test('a phone gets through the passcode, opens Lamp, and opens a result link', async ({ page, remote }) => {
  const entrance = await remote.start({ plainCookies: true });

  await test.step('the passcode', async () => {
    await page.goto(remote.phoneUrl(entrance));
    await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
    await entrance.unlockPage(page);
  });

  await test.step('the board opens on its first lane', async () => {
    await expect(page.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
    await expect(page.getByRole('article', { name: /Restore a board from JSON/ })).toBeVisible();
  });

  await test.step('the bottom bar opens Lamp and goes back to the board', async () => {
    await phoneBar(page).getByRole('button', { name: 'Lamp' }).click();
    await expect(page.getByRole('region', { name: 'Lamp' })).toBeVisible();
    await phoneBar(page).getByRole('button', { name: 'Board' }).click();
    await expect(page.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
  });

  await test.step("a result's deep link opens the card on that result", async () => {
    cliOk(mainProject, ['result', 'add', '12', '--summary=The answer was applied.', '--actor', 'ai'], remote.home);
    // WebKit aborts a navigation that starts while the previous document still has module scripts loading, and reports
    // it as an internal error. The board's lazily imported chunks are done once the network goes quiet; no navigation
    // waits on it, so this is the one signal for it.
    await page.waitForLoadState('networkidle');
    await page.goto(remote.phoneUrl(entrance, '&task=12&result=1'));
    const drawer = page.getByRole('dialog');
    await expect(drawer).toBeVisible();
    await expect(drawer.getByRole('tab', { name: 'Results' })).toHaveAttribute('aria-selected', 'true');
    const target = drawer.locator('[data-result-version="1"]');
    await expect(target).toHaveAttribute('data-focused', 'true');
    await expect(target).toContainText('The answer was applied.');
  });
});
