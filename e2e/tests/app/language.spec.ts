import { cliOk, listTasks, mainProject, nextTaskId, resetBoard, taskBody } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { getPreferences } from '../../helpers/preferences';
import { openHeaderItem, readBoardAfterReset, waitForSync } from '../../helpers/ui';

// The language of the screen: a Japanese browser still starts in English, the choice in Settings applies at once and
// is saved on the server, and what people entered on the board is never translated. The reset board's cards are
// #11 (running), #12 (waiting on a question), and #13 (idle), all in Doing.
test.use({ locale: 'ja-JP' });

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
});

const lane = (page: Page, name: string) => page.getByRole('region', { name });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

test('a Japanese browser starts in English, and nothing saved means English', async ({ page }) => {
  expect(await page.evaluate(() => navigator.language)).toBe('ja-JP');
  expect((await getPreferences()).locale).toBe('en');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('banner')).toContainText('Agent Board');
  await expect(lane(page, 'Todo')).toBeVisible();
  await expect(lane(page, 'Doing')).toBeVisible();

  await openHeaderItem(page, 'Settings');
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(settings.getByRole('radio', { name: 'English' })).toHaveAttribute('aria-checked', 'true');
  await expect(settings.getByRole('radio', { name: '日本語' })).toHaveAttribute('aria-checked', 'false');
});

test('switching to Japanese applies at once, is saved, and survives a reload; switching back works too', async ({ page }) => {
  await openHeaderItem(page, 'Settings');
  await page.getByRole('dialog', { name: 'Settings', exact: true }).getByRole('radio', { name: '日本語' }).click();

  // The choice applies at once and the dialog stays open; the board behind it is inert until it closes.
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  await expect(page.getByRole('dialog', { name: '設定', exact: true })).toBeVisible();
  await expect(page.getByRole('radio', { name: '日本語' })).toHaveAttribute('aria-checked', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(lane(page, '未着手').getByRole('heading', { level: 2 })).toHaveText('未着手');
  await expect(lane(page, '進行中').getByRole('heading', { level: 2 })).toHaveText('進行中');
  await expect(lane(page, '完了').getByRole('heading', { level: 2 })).toHaveText('完了');
  await expect(task(page, 11)).toContainText('稼働中');
  await expect(task(page, 12)).toContainText('回答待');
  await expect(task(page, 13)).toContainText('未稼働');
  await expect(page.getByRole('contentinfo')).toContainText('8件');
  await expect(page.getByRole('contentinfo').getByRole('status')).toHaveText(/^同期済み \d{2}:\d{2}$/);

  // The server and the browser both hold the choice.
  await expect.poll(async () => (await getPreferences()).locale).toBe('ja');
  await expect(page.evaluate(() => localStorage.getItem('agboard.locale'))).resolves.toBe('ja');
  await page.reload();
  await expect(page.getByRole('contentinfo').getByRole('status')).toHaveText(/^同期済み/);
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
  await expect(lane(page, '未着手')).toBeVisible();
  await expect(task(page, 12)).toContainText('回答待');

  await openHeaderItem(page, '設定');
  await page.getByRole('radio', { name: 'English' }).click();
  await expect(page.getByRole('dialog', { name: 'Settings', exact: true })).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(lane(page, 'Todo')).toBeVisible();
  await expect(task(page, 12)).toContainText('Awaiting answer');
  await expect.poll(async () => (await getPreferences()).locale).toBe('en');
});

test('the board data is not translated, and switching the language changes no card', async ({ page }) => {
  const before = listTasks(mainProject);
  await openHeaderItem(page, 'Settings');
  await page.getByRole('dialog', { name: 'Settings', exact: true }).getByRole('radio', { name: '日本語' }).click();
  await page.keyboard.press('Escape');
  await expect(page.locator('html')).toHaveAttribute('lang', 'ja');

  await expect(task(page, 12).locator('..').getByRole('button', { name: '質問に回答する' })).toBeVisible();
  // The question the agent asked is the agent's own text, so the card does not translate it.
  await expect(task(page, 12).locator('..')).not.toContainText('Waiting for confirmation on how to replace a board.');
  await task(page, 12).click();
  const panel = page.getByRole('complementary', { name: 'タスクの詳細' });
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Restore a board from JSON');
  // A task in progress shows the agent's state only, not its lane. The meta line has no name of its own.
  await expect(panel.locator('.detail__meta')).toContainText('回答待');
  await expect(panel.locator('.detail__meta')).not.toContainText('進行中');
  await expect(panel.getByRole('tab', { name: '本文' })).toHaveAttribute('aria-selected', 'true');
  // The count is known once the log is read, so the tab is pressed by its plain name first.
  await panel.getByRole('tab', { name: /^履歴/ }).click();
  await expect(panel.getByRole('tab', { name: '履歴 3' })).toBeVisible();
  await expect(panel.getByRole('tabpanel').getByRole('listitem')).toHaveText([
    '10/02 10:36Waiting for confirmation on how to replace a board.',
    '10/02 01:10Moved task from Todo to Doing.',
    '10/02 00:20Created task in Todo.',
  ]);
  // The conditions are called 完了条件 on every screen.
  await panel.getByRole('tab', { name: /^完了条件/ }).click();
  await expect(panel.getByRole('tabpanel')).toContainText('It works.');
  await expect(panel).not.toContainText(/受入|受け入れ/);
  expect(listTasks(mainProject)).toEqual(before);
});

test('a card entered in English keeps its title and text exactly in the Japanese screen', async ({ page }) => {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Draft the release note', '--assignee', 'human', '--actor', 'human', `--desc=${taskBody('Line one\n\nLine two')}`]);
  await expect(lane(page, 'Todo').getByRole('button', { name: new RegExp(`^#${id} User Draft the release note `) })).toBeVisible();
  await openHeaderItem(page, 'Settings');
  await page.getByRole('dialog', { name: 'Settings', exact: true }).getByRole('radio', { name: '日本語' }).click();
  await page.keyboard.press('Escape');

  const entered = lane(page, '未着手').getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
  await expect(entered).toContainText('Draft the release note');
  await entered.click();
  const panel = page.getByRole('complementary', { name: 'タスクの詳細' });
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Draft the release note');
  await expect(panel.getByText('Line one')).toBeVisible();
  await expect(panel.getByText('Line two')).toBeVisible();
  expect(listTasks(mainProject).find((card) => card.id === id)?.title).toBe('Draft the release note');
});
