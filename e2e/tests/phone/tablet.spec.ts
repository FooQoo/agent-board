import { openMessageList } from '../../helpers/answer';
import { openAskAi } from '../../helpers/ask-ai';
import { card, lane } from '../../helpers/board-ui';
import { expect, test } from '../../helpers/fixtures';
import { finger } from '../../helpers/phone';
import { openFreshBoard } from '../../helpers/questions';
import { settledBox } from '../../helpers/ui';

// The PC board on a touch tablet: swipes in the Messages modal and the task details, the cue to lanes the open details
// hide, and an Ask AI dialog that leaves the keyboard down. The phone's Messages sheet swipe is in messages/swipe-phone.spec.ts.

test.describe('an iPad held sideways', () => {
  // A touch screen wide enough for the PC board, so Messages is a modal and the task details sit in the side panel.
  test.use({ viewport: { width: 1180, height: 820 }, hasTouch: true });

  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('a finger swipe anywhere in the Messages modal body switches the tabs', async ({ page }) => {
    const modal = await openMessageList(page);
    const [fromAi, fromYou] = await modal.getByRole('tab').all();
    await expect(fromAi).toHaveAttribute('aria-selected', 'true');
    // The shown tab's page holds the rows. Its grandparent is the swiped viewport, which has no role or name (the
    // pages of the other tabs are hidden, and role queries leave them out).
    const box = await settledBox(modal.getByRole('tabpanel').locator('xpath=../..'));
    // Low in the body, well below the rows: the whole body is the swipe area.
    const y = box.y + box.height - 30;
    await finger(page, { x: box.x + box.width - 40, y }, { x: box.x + 40, y });
    await expect(fromYou).toHaveAttribute('aria-selected', 'true');
    await finger(page, { x: box.x + 40, y }, { x: box.x + box.width - 40, y });
    await expect(fromAi).toHaveAttribute('aria-selected', 'true');
  });

  test('a finger swipe on the task details slides to the next tab and back', async ({ page }) => {
    await page.getByRole('button', { name: /^#13(?!\d)/ }).click();
    const panel = page.getByRole('complementary', { name: 'Task details' });
    const description = panel.getByRole('tab', { name: 'Description' });
    await expect(description).toHaveAttribute('aria-selected', 'true');
    // The tabs' pages sit in one sliding strip that has no role or name.
    const box = await settledBox(panel.locator('.detail__pages'));
    const y = box.y + box.height / 2;
    await finger(page, { x: box.x + box.width - 30, y }, { x: box.x + 30, y });
    await expect(description).toHaveAttribute('aria-selected', 'false');
    await expect(panel.getByRole('tabpanel')).toHaveCount(1);
    await finger(page, { x: box.x + 30, y }, { x: box.x + box.width - 30, y });
    await expect(description).toHaveAttribute('aria-selected', 'true');
    await expect(panel.getByRole('tabpanel')).toContainText('Check the layout at 1280, 800, and 480 px.');
  });
});

test.describe('an iPad held upright', () => {
  test.use({ viewport: { width: 834, height: 1194 }, hasTouch: true, isMobile: true });

  test('opening the Ask AI dialog leaves the software keyboard down', async ({ page }) => {
    await openFreshBoard(page);
    const dialog = await openAskAi(page);
    await expect.poll(() => dialog.evaluate((el) => el.contains(document.activeElement))).toBe(true);
    const focused = await page.evaluate(() => {
      const active = document.activeElement as HTMLElement | null;
      return { tag: active?.tagName, editable: active?.isContentEditable === true };
    });
    expect(['INPUT', 'TEXTAREA']).not.toContain(focused.tag);
    expect(focused.editable).toBe(false);
  });
});

// A portrait tablet (768px) shows the PC board. With a card open, the lanes scroll two at a time and a cue says that
// lanes are hidden on a side; pressing it brings them in.
test.describe('a portrait tablet', () => {
  test.use({ viewport: { width: 768, height: 1024 }, hasTouch: true });

  test('an open card hides the lanes on its left, and the cue brings them in', async ({ page }) => {
    await openFreshBoard(page);
    await card(page, 'Done', 8).click();
    await expect(page.getByRole('complementary', { name: 'Task details' })).toBeVisible();
    const hint = page.getByRole('button', { name: 'Show the lanes on the left' });
    await expect(hint).toBeVisible();
    // The Backlog lane is the first of the four, out of view to the left of the open card's lane.
    await expect(lane(page, 'Backlog')).not.toBeInViewport();
    // The cue's button brings the lanes on the left in, a lane at a time, until there are none on that side.
    await expect(async () => {
      if (await hint.isVisible()) await hint.click();
      await expect(hint).toHaveCount(0, { timeout: 1000 });
    }).toPass({ timeout: 10_000 });
    await expect(lane(page, 'Backlog')).toBeInViewport({ ratio: 1 });
  });
});
