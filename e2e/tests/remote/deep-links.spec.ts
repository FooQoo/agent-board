import { cliOk, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';

// A link that names a card, a result or a question reaches its target through the entrance: the passcode screen is drawn
// in place, so the whole address survives the unlock, and the board then opens that card. The same links on a board
// without the entrance are in phone/result-link.spec.ts. Each test has an entrance and a data area of its own with the
// sample board.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, locale: 'en-US', timezoneId: 'UTC' });

test('a result link asks for the passcode and then opens the card on that result', async ({ page, remote }) => {
  cliOk(mainProject, ['result', 'add', '13', '--summary=The display was checked on the phone.', '--actor', 'ai'], remote.home);
  const entrance = await remote.start();
  await page.goto(remote.phoneUrl(entrance, '&task=13&result=1'));
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await entrance.unlockPage(page);

  const drawer = page.getByRole('dialog');
  await expect(drawer).toBeVisible();
  await expect(drawer.getByRole('tab', { name: 'Results' })).toHaveAttribute('aria-selected', 'true');
  // A result is a block with no role; it carries its version and whether the link focused it.
  const target = drawer.locator('[data-result-version="1"]');
  await expect(target).toHaveAttribute('data-focused', 'true');
  await expect(target).toContainText('The display was checked on the phone.');
  expect(new URL(page.url()).searchParams.get('task')).toBe('13');
});

test('a question link asks for the passcode and then opens that question', async ({ page, remote }) => {
  const entrance = await remote.start();
  // Q-1 is the question card #12 waits on in the sample board.
  await page.goto(remote.phoneUrl(entrance, '&task=12&question=Q-1'));
  await expect(page.getByRole('heading', { name: 'Enter the passcode' })).toBeVisible();
  await entrance.unlockPage(page);
  await expect(page.getByRole('dialog')).toContainText('Waiting for confirmation on how to replace a board.');
});
