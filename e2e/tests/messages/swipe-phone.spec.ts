import { openMessageList } from '../../helpers/answer';
import { expect, test } from '../../helpers/fixtures';
import { openFreshBoard } from '../../helpers/questions';
import { settledBox } from '../../helpers/ui';

// An iPhone-sized touch screen with the reset board's one open question: the swipe starts low in the sheet,
// well below the only row, where nothing but the sheet can take it.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

test.beforeEach(async ({ page }) => {
  await openFreshBoard(page);
});

test('a finger swipe low in the Messages sheet switches the tabs', async ({ page }) => {
  const sheet = await openMessageList(page);
  const [fromAi, fromYou] = await sheet.getByRole('tab').all();
  await expect(fromAi).toHaveAttribute('aria-selected', 'true');
  // The shown tab's page holds the row. Its parent is the swiped viewport, which has no role or name, so it is
  // reached through the page (the pages of the other tabs are hidden, and role queries leave them out).
  const shown = sheet.getByRole('tabpanel');
  const row = shown.getByRole('button').first();
  await expect(row).toBeVisible();
  // The sheet slides up first: measure once it has stopped.
  const box = await settledBox(shown.locator('xpath=../..'));
  const rowBox = await row.boundingBox();
  if (!rowBox) throw new Error('The sheet did not render.');
  // Well below the row.
  const y = box.y + box.height - 40;
  expect(y).toBeGreaterThan(rowBox.y + rowBox.height + 100);

  const cdp = await page.context().newCDPSession(page);
  const swipe = async (from: number, to: number) => {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: from, y }] });
    for (let i = 1; i <= 10; i += 1) {
      const x = from + ((to - from) * i) / 10;
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y }] });
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  };
  await swipe(box.x + box.width - 20, box.x + 20);
  await expect(fromYou).toHaveAttribute('aria-selected', 'true');
  await swipe(box.x + 20, box.x + box.width - 20);
  await expect(fromAi).toHaveAttribute('aria-selected', 'true');
});
