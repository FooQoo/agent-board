import { expect, test, type Locator, type Page } from '@playwright/test';
import { openHeaderItem, openHeaderMenu } from '../helpers/ui';

// The browser demo as GitHub Pages publishes it: the documentation site with the demo build in
// its demo/ folder. The board lives in the page, so every test starts from the sample data.

const lane = (page: Page, name: 'Todo' | 'Doing' | 'Done'): Locator => page.getByRole('region', { name });
const task = (scope: Page | Locator, id: number): Locator =>
  scope.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const details = (page: Page): Locator => page.getByRole('complementary', { name: 'Task details' });

/** Opens the demo and waits for the sample board. Returns the uncaught page errors, which each test expects to stay empty. */
async function openDemo(page: Page): Promise<string[]> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('./');
  await expect(task(page, 15)).toBeVisible();
  return errors;
}

/** Moves a card with a real drag to another lane. The move is made at once, with no dialog. */
async function dragTaskTo(page: Page, id: number, to: 'Todo' | 'Doing' | 'Done'): Promise<void> {
  const source = await task(page, id).boundingBox();
  const target = await lane(page, to).boundingBox();
  if (!source || !target) throw new Error('Could not measure the drag source and target.');
  await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
  await page.mouse.down();
  await page.mouse.move(source.x + source.width / 2 + 24, source.y + source.height / 2, { steps: 4 });
  await page.mouse.move(target.x + 100, target.y + 100, { steps: 12 });
  await page.mouse.up();
  await expect(page.getByRole('dialog')).toHaveCount(0);
}

// The demo starts in the browser's language. These tests run in an English browser.
test.describe('in an English browser', () => {
  test.use({ locale: 'en-US' });

  test('DEMO-01: a card moves, and a checked condition completes another', async ({ page }) => {
    const errors = await openDemo(page);

    // A card moves from Todo to Doing.
    await expect(task(lane(page, 'Todo'), 15)).toBeVisible();
    await dragTaskTo(page, 15, 'Doing');
    await expect(task(lane(page, 'Doing'), 15)).toBeVisible();
    await expect(task(lane(page, 'Todo'), 15)).toHaveCount(0);

    // Card 11 is running, so its conditions cannot be checked.
    await task(page, 11).click();
    const panel = details(page);
    await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Implement task moves');
    await panel.getByRole('tab', { name: 'Conditions' }).click();
    await expect(panel.getByRole('checkbox', { name: 'The history keeps the reason' })).toBeDisabled();

    // Checking the last condition of a card the agent is not working on moves it to Done, as
    // `agboard serve` does.
    await task(page, 13).click();
    await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Check the board display');
    await expect(task(lane(page, 'Doing'), 13)).toContainText('1/2');
    await panel.getByRole('tab', { name: 'Conditions' }).click();
    await panel.getByRole('checkbox', { name: 'Nothing scrolls sideways at 480 px' }).check();
    await expect(task(lane(page, 'Done'), 13)).toBeVisible();
    await expect(task(lane(page, 'Doing'), 13)).toHaveCount(0);
    await panel.getByRole('tab', { name: /^History/ }).click();
    await expect(panel.getByRole('tabpanel')).toContainText('All acceptance conditions are complete.');
    expect(errors).toEqual([]);
  });

  test('DEMO-02: the board hides the features a static site cannot offer, and a reload starts afresh', async ({
    page,
  }) => {
    const errors = await openDemo(page);

    // No project Docs: the demo has no files on a computer to open.
    const menu = await openHeaderMenu(page);
    await expect(menu.getByRole('menuitem', { name: 'Settings' })).toBeVisible();
    await expect(menu.getByRole('menuitem', { name: 'Docs' })).toHaveCount(0);

    // No remote connection: there is no `agboard serve` for a phone to reach.
    await menu.getByRole('menuitem', { name: 'Settings' }).click();
    const settings = page.getByRole('dialog', { name: 'Settings' });
    await expect(settings).toBeVisible();
    await expect(settings.getByText('Remote connection')).toHaveCount(0);
    await settings.getByRole('button', { name: 'Close' }).click();

    // A reload starts again from the sample data.
    await dragTaskTo(page, 15, 'Doing');
    await expect(task(lane(page, 'Doing'), 15)).toBeVisible();
    await page.reload();
    await expect(task(lane(page, 'Todo'), 15)).toBeVisible();
    expect(errors).toEqual([]);
  });
});

// At phone width the demo shows the phone screen: one lane at a time, and a card held and slid open for its buttons.
test.describe('at phone width in an English browser', () => {
  test.use({ locale: 'en-US', viewport: { width: 390, height: 844 }, hasTouch: true });

  test('DEMO-01P: a held card slides open and moves to another lane', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('./');
    await page.getByRole('tab', { name: /^Todo/ }).click();
    const card = page.locator('[data-swipe-card]').filter({ has: page.getByRole('article', { name: /^#15(?!\d)/ }) });
    await expect(card).toBeVisible();
    // The lanes slide when the tab changes: measure the card only after it stopped moving.
    let last = '';
    await expect.poll(async () => {
      const now = JSON.stringify(await card.boundingBox());
      const still = now === last;
      last = now;
      return still;
    }).toBe(true);
    // Hold the card until it is chosen, then slide it to the left without lifting (Chrome DevTools Protocol touch).
    const box = await card.boundingBox();
    if (!box) throw new Error('Could not measure the card.');
    const y = box.y + box.height / 2;
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: box.x + box.width * 0.8, y }] });
    await expect(card).toHaveAttribute('data-armed', 'true');
    for (let step = 1; step <= 12; step += 1) {
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: box.x + box.width * (0.8 - 0.6 * (step / 12)), y }],
      });
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await cdp.detach();
    await expect(card).toHaveAttribute('data-revealed', 'right');
    await page.getByRole('button', { name: 'Move #15 to Doing' }).tap();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.getByRole('tab', { name: /^Doing/ }).click();
    await expect(page.locator('[role="tabpanel"]:not([inert])').getByRole('article', { name: /^#15(?!\d)/ })).toBeVisible();
    expect(errors).toEqual([]);
  });
});

// A Japanese browser starts the demo in Japanese: the screens and the sample data.
test.describe('in a Japanese browser', () => {
  test.use({ locale: 'ja-JP' });

  test('DEMO-03: the screens and the sample cards start in Japanese', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('./');
    await expect(page.getByRole('region', { name: '未着手' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');

    const cards = page.locator('main .card');
    await expect(cards.filter({ hasText: 'タスクの移動を実装する' })).toHaveCount(1);
    await expect(cards.filter({ hasText: 'セットアップガイドを書く' })).toHaveCount(1);
    await expect(cards.filter({ hasText: 'Implement task moves' })).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  test('DEMO-04: a language chosen in the settings lasts until the page is reloaded', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('./');
    await expect(page.getByRole('region', { name: '未着手' })).toBeVisible();

    // A sample card's details and acceptance conditions are in Japanese.
    await task(page, 11).click();
    const panel = page.getByRole('complementary', { name: 'タスクの詳細' });
    await expect(panel.getByRole('heading', { level: 2 })).toHaveText('タスクの移動を実装する');
    await panel.getByRole('tab', { name: '完了条件' }).click();
    await expect(panel.getByRole('checkbox', { name: '履歴に理由が残る' })).toBeVisible();

    // Switching to English changes the screens at once; the sample data keeps its words.
    await openHeaderItem(page, '設定');
    const settings = page.getByRole('dialog', { name: '設定' });
    await settings.getByRole('radio', { name: 'English' }).click();
    await expect(page.getByRole('dialog', { name: 'Settings' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(lane(page, 'Todo')).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');

    // A reload starts afresh in the browser's language.
    await page.reload();
    await expect(page.getByRole('region', { name: '未着手' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
    expect(errors).toEqual([]);
  });
});
