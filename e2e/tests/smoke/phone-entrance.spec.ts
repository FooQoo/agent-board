import { answerButton, fillAnswer, openAnswer, send } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { cliOk, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';

// The phone entrance in Safari's engine (the `webkit-iphone` project runs only this spec, on an iPhone 13): the first
// visit through ngrok's warning page, the passcode, the board, an answer to a question, and a result's deep link, in one
// ordered flow. WebKit handles cookies, stylesheets and module scripts differently from Chromium, so a regression there
// shows only here. The same steps are covered one by one in Chromium by remote/ and phone/; the Chromium project does
// not run this spec. The warning page and the Edge are emulated by the phone entrance (helpers/phone-entrance.mjs),
// (its session cookie loses `Secure`, which WebKit refuses over http though the real Edge is https),
// and the data area is the sample board of the suite: #12 waits on a question, #13 is idle in Doing.
test.use({ locale: 'en-US', timezoneId: 'UTC' });

test('a phone gets through the warning page and the passcode, answers a question, and opens a result link', async ({ page, remote }) => {
  const entrance = await remote.start({ warning: true, plainCookies: true });

  await test.step('the warning page, then the passcode', async () => {
    const warned: string[] = [];
    page.on('response', (response) => {
      const kind = response.request().resourceType();
      if ((kind === 'script' || kind === 'stylesheet') && (response.headers()['content-type'] ?? '').includes('text/html')) {
        warned.push(response.url());
      }
    });
    await page.goto(remote.phoneUrl(entrance));
    await page.getByRole('button', { name: 'Visit Site' }).click();
    await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
    // A script or stylesheet that came back as the warning page would leave the board blank.
    expect(warned).toEqual([]);
    await entrance.unlockPage(page);
  });

  await test.step('the board opens on its first lane', async () => {
    await expect(page.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
    await expect(page.getByRole('article', { name: /Restore a board from JSON/ })).toBeVisible();
  });

  await test.step('the question is answered from the sheet and reaches the shared files', async () => {
    const sheet = await openAnswer(page, 12);
    await fillAnswer(sheet, { choice: 'Keep compatibility (recommended)', text: 'Answered on the iPhone.' });
    await send(page);
    await closeMessages(page);
    await expect(answerButton(page, 12)).toHaveCount(0);
    const task = JSON.parse(cliOk(mainProject, ['show', '12', '--json'], remote.home).stdout).task as {
      pendingRequestId: string | null;
      history: { reason: string }[];
    };
    expect(task.pendingRequestId).toBeNull();
    expect(task.history.at(-1)?.reason).toContain('Answered on the iPhone.');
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
