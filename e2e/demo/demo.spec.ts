import { expect, test, type Locator, type Page } from '@playwright/test';
import { openHeaderItem, openHeaderMenu } from '../helpers/ui';

// The browser demo as GitHub Pages publishes it: the documentation site with the demo build in
// its demo/ folder. The board lives in the page, so every test starts from the sample data and
// the first-run guide.

const lane = (page: Page, name: 'Todo' | 'Doing' | 'Done'): Locator => page.getByRole('region', { name });
const task = (scope: Page | Locator, id: number): Locator =>
  scope.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const details = (page: Page): Locator => page.getByRole('complementary', { name: 'Task details' });

/**
 * Opens the demo and waits for the first-run guide, which starts on every page load. Returns the
 * uncaught page errors, which each test expects to stay empty.
 */
async function openDemo(page: Page): Promise<string[]> {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('./');
  await expect(page.getByText('Try Agent Board')).toBeVisible();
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

  test('DEMO-01: the guide runs to the end, then a card moves and a checked condition completes another', async ({
    page,
  }) => {
    const errors = await openDemo(page);

    // AC-1: the guide plays the AI in the page. The visitor sends a sample request, the guide
    // plans it, asks a question, and finishes the cards after the answer; none of it is part of the board.
    await page.getByRole('button', { name: 'Start guide' }).click();
    await expect(page.getByText('Guide 1 / 5')).toBeVisible();
    const ask = page.getByRole('dialog', { name: 'Ask AI' });
    await expect(ask.getByRole('textbox')).toHaveValue(/monthly report/);
    await ask.getByRole('button', { name: 'Send request' }).click();

    await expect(page.getByText('Guide 2 / 5')).toBeVisible();
    await expect(page.getByText('The agent made a plan')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click();

    await expect(page.getByText('Guide 3 / 5')).toBeVisible();
    await expect(page.locator('.onboarding-panel__badge')).toHaveText('Waiting for you');
    const stage = page.getByRole('dialog', { name: 'Guide' });
    await stage.getByRole('button', { name: 'Answer the question' }).click();
    const guideAnswer = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Note' }) });
    await guideAnswer.getByLabel('This month only').check();
    await guideAnswer.getByRole('button', { name: 'Send answer', exact: true }).click();

    await expect(page.getByText('Guide 4 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click({ timeout: 15_000 });
    await expect(page.getByText('Guide 5 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByText('You have completed the guide')).toBeVisible({ timeout: 15_000 });
    await page.getByRole('button', { name: 'Finish and get started' }).click();
    await expect(page.getByRole('dialog', { name: 'Guide' })).toHaveCount(0);
    await expect(page.locator('main .card').filter({ hasText: "Gather this month's numbers" })).toHaveCount(0);

    // AC-2: after the guide the board is free to use. A card moves from Todo to Doing.
    await expect(task(lane(page, 'Todo'), 15)).toBeVisible();
    await dragTaskTo(page, 15, 'Doing');
    await expect(task(lane(page, 'Doing'), 15)).toBeVisible();
    await expect(task(lane(page, 'Todo'), 15)).toHaveCount(0);

    // The demo starts with one open question, on card #12. Answering it leaves the band empty.
    await expect(page.locator('main [data-decision-answer]')).toHaveCount(1);
    const card12 = page.locator('.card__item').filter({ has: task(page, 12) });
    await card12.getByRole('button', { name: 'Answer the question' }).click();
    const answer = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Note' }) });
    await answer.getByLabel('Keep the data').check();
    await answer.getByRole('button', { name: 'Send answer', exact: true }).click();
    // The question leaves the dialog; the list of the other messages may stay open in its place.
    await expect(page.getByRole('region', { name: 'Your answer' })).toHaveCount(0);
    if (await page.getByRole('dialog').isVisible()) await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(task(page, 12)).not.toContainText('Pending');
    await expect(page.locator('main [data-decision-answer]')).toHaveCount(0);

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

  test('DEMO-01P: at phone width the guide runs to the end, with the answer given in the sheet', async ({
    page,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const errors = await openDemo(page);
    await page.getByRole('button', { name: 'Start guide' }).click();
    await expect(page.getByText('Guide 1 / 5')).toBeVisible();
    await page.getByRole('dialog', { name: 'Ask AI' }).getByRole('button', { name: 'Send request' }).click();
    await expect(page.getByText('Guide 2 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByText('Guide 3 / 5')).toBeVisible();
    await page.getByRole('dialog', { name: 'Guide' }).getByRole('button', { name: 'Answer the question' }).click();
    const sheet = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'Note' }) });
    await sheet.getByLabel('This month only').check();
    await sheet.getByRole('button', { name: 'Send answer', exact: true }).click();
    await expect(page.getByText('Guide 4 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click({ timeout: 15_000 });
    await expect(page.getByText('Guide 5 / 5')).toBeVisible();
    await page.getByRole('button', { name: 'Next' }).click();
    await expect(page.getByText('You have completed the guide')).toBeVisible({ timeout: 15_000 });
    await page.getByRole('button', { name: 'Finish and get started' }).click();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    expect(errors).toEqual([]);
  });

  test('DEMO-02: skipping the guide shows the board without the features a static site cannot offer', async ({
    page,
  }) => {
    const errors = await openDemo(page);
    await page.getByRole('button', { name: 'Skip' }).click();
    await expect(page.getByText('Try Agent Board')).toBeHidden();
    await expect(task(lane(page, 'Todo'), 15)).toBeVisible();

    // No project Docs: the demo has no files on a computer to open.
    const menu = await openHeaderMenu(page);
    await expect(menu.getByRole('menuitem', { name: 'Settings' })).toBeVisible();
    await expect(menu.getByRole('menuitem', { name: 'Docs' })).toHaveCount(0);

    // No remote connection: there is no `agboard serve` for a phone to reach.
    await menu.getByRole('menuitem', { name: 'Settings' }).click();
    const settings = page.getByRole('dialog', { name: 'Settings' });
    await expect(settings.getByRole('region', { name: 'Tutorial' })).toBeVisible();
    await expect(settings.getByText('Remote connection')).toHaveCount(0);
    await settings.getByRole('button', { name: 'Close' }).click();

    // A reload starts again from the sample data, with the guide offered again.
    await dragTaskTo(page, 15, 'Doing');
    await expect(task(lane(page, 'Doing'), 15)).toBeVisible();
    await page.reload();
    await expect(page.getByText('Try Agent Board')).toBeVisible();
    await page.getByRole('button', { name: 'Skip' }).click();
    await expect(task(lane(page, 'Todo'), 15)).toBeVisible();
    expect(errors).toEqual([]);
  });
});

// A Japanese browser starts the demo in Japanese: the screens, the guide, and the sample data.
test.describe('in a Japanese browser', () => {
  test.use({ locale: 'ja-JP' });

  test('DEMO-03: the screens, the guide and the sample cards start in Japanese', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('./');
    const welcome = page.getByRole('dialog', { name: 'Agent Board を体験しましょう' });
    await expect(welcome).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');

    // The sample board behind the guide is in Japanese too.
    const cards = page.locator('main .card');
    await expect(cards.filter({ hasText: 'タスクの移動を実装する' })).toHaveCount(1);
    await expect(cards.filter({ hasText: 'セットアップガイドを書く' })).toHaveCount(1);
    await expect(cards.filter({ hasText: 'Implement task moves' })).toHaveCount(0);

    // The guide speaks Japanese and its plan is in Japanese. It is drawn over the board.
    await welcome.getByRole('button', { name: 'ガイドを始める' }).click();
    await expect(page.getByText('使い方ガイド 1 / 5')).toBeVisible();
    const ask = page.getByRole('dialog', { name: 'AI に依頼' });
    await expect(ask.getByRole('textbox')).toHaveValue(/月次レポート/);
    await ask.getByRole('button', { name: '依頼する' }).click();
    await expect(page.getByText('使い方ガイド 2 / 5')).toBeVisible();
    await expect(page.getByRole('dialog', { name: '使い方ガイド', exact: true }).getByText('今月の数値を集める')).toBeVisible();
    await expect(cards.filter({ hasText: '今月の数値を集める' })).toHaveCount(0);

    expect(errors).toEqual([]);
  });

  test('DEMO-04: a language chosen in the settings lasts until the page is reloaded', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto('./');
    await page.getByRole('button', { name: 'スキップ' }).click();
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

    // A reload starts afresh in the browser's language, with the guide in Japanese again.
    await page.reload();
    await expect(page.getByRole('dialog', { name: 'Agent Board を体験しましょう' })).toBeVisible();
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
    await page.getByRole('button', { name: 'スキップ' }).click();
    await expect(page.getByRole('region', { name: '未着手' })).toBeVisible();
    expect(errors).toEqual([]);
  });
});
