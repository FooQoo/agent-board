import { expect, test, type Page } from '../helpers/fixtures';
import { resetBoard, mainProject } from '../helpers/cli';
import { answerButton, answerNote, laterButton, openAnswer } from '../helpers/answer';

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await expect(page.getByRole('contentinfo').getByRole('status')).toHaveText(/^Synced/);
});

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

test('with no task selected the panel shows a hint', async ({ page }) => {
  await expect(details(page)).toContainText('Select a task to see its details.');
  await expect(details(page).getByRole('button', { name: 'Close details' })).toHaveCount(0);
  await expect(details(page).getByRole('button', { name: 'Archive task' })).toHaveCount(0);
});

test('selecting a task shows its column, state, and description with line breaks', async ({ page }) => {
  await task(page, 13).click();
  const panel = details(page);
  await expect(panel).toContainText('#13');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Check the board display');
  // A task in progress shows the agent's state only, not its lane.
  await expect(panel.locator('.detail__meta')).toContainText('Idle');
  await expect(panel.locator('.detail__meta')).not.toContainText('Doing');
  await expect(panel.getByRole('tab', { name: 'Description' })).toHaveAttribute('aria-selected', 'true');
  await expect(task(page, 13)).toHaveAttribute('aria-current', 'true');

  // The description is shown as written, with its line break kept.
  const description = panel.getByRole('tabpanel').getByText('Check the layout at 1280, 800, and 480 px.');
  expect(await description.evaluate((element) => (element as HTMLElement).innerText)).toBe(
    'Check the layout at 1280, 800, and 480 px.\nLook for horizontal scrolling.',
  );
  const lineHeight = await description.evaluate((element) => parseFloat(getComputedStyle(element).lineHeight));
  expect((await description.boundingBox())!.height).toBeGreaterThan(lineHeight * 1.5);
});

test('the panel shows the run state and the reason for Doing tasks, and an empty description', async ({
  page,
}) => {
  const panel = details(page);

  await task(page, 12).click();
  await expect(panel).toContainText('Awaiting answer');
  // The pause icon shows on the card and in the detail alike.
  await expect(task(page, 12).locator('.status-label svg')).toHaveCount(1);
  await expect(panel.locator('.detail__meta .status-label--awaiting-answer svg')).toHaveCount(1);
  // The request is answered on the card, so the details do not repeat it.
  await expect(panel.getByRole('region', { name: 'The agent is waiting for your answer' })).toHaveCount(0);
  // The card shows only the button; the answer is entered in its dialog, and Later closes it without sending.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await openAnswer(page);
  await answerNote(page).fill('Typed in place');
  await laterButton(page).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // Nothing was sent: the question is still open on the card, and the dialog opens with an empty note.
  await expect(answerButton(page, 12)).toBeVisible();
  await openAnswer(page);
  await expect(answerNote(page)).toHaveValue('');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await task(page, 11).click();
  await expect(panel).toContainText('Running');
  await expect(panel).not.toContainText('Waiting for confirmation');
  // The loader turns on the board card only; in the detail it is shown still.
  await expect(task(page, 11).locator('.spinner')).toHaveCSS('animation-name', 'spin');
  await expect(panel.locator('.detail__meta .status-label--running svg')).toHaveCount(1);
  await expect(panel.locator('.detail__meta .status-label--running svg')).toHaveCSS('animation-name', 'none');
  await expect(task(page, 11).locator('.assignee-label svg, .card-agent')).toHaveCount(1);
  // The header shows one state, and no robot icon for an AI card.
  await expect(panel.locator('.detail__meta .status-label')).toHaveCount(1);
  await expect(panel.locator('.detail__top .assignee-label, .detail__meta .assignee-label')).toHaveCount(0);

  // A card outside Doing has a column and no run state. Archive is the right end of the toolbar beside the tabs.
  await task(page, 8).click();
  await expect(panel).toContainText('Done');
  const tabsBox = (await panel.getByRole('tablist').boundingBox())!;
  const toolbar = panel.getByRole('toolbar', { name: 'Task actions' });
  const toolbarButtons = toolbar.getByRole('button');
  await expect(toolbarButtons).toHaveText(['Open full screen', '']);
  await expect(toolbarButtons.first()).toHaveAttribute('title', 'Open full screen (task)');
  await expect(toolbarButtons.first()).toHaveAccessibleName('Open full screen (task)');
  await expect(toolbarButtons.last()).toHaveAccessibleName('Archive task');
  // At the default 360px detail width, the label and its icon fit
  // so the tabs and the actions remain on one line.
  const previewBounds = (await toolbarButtons.first().boundingBox())!;
  const toolbarBounds = (await toolbar.boundingBox())!;
  expect(previewBounds.width).toBeGreaterThanOrEqual(29);
  expect(previewBounds.x + previewBounds.width).toBeLessThanOrEqual(toolbarBounds.x + toolbarBounds.width);
  expect(await toolbar.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
  const archiveBox = (await toolbarButtons.last().boundingBox())!;
  const previewBox = (await toolbarButtons.first().boundingBox())!;
  expect(archiveBox.x).toBeGreaterThan(previewBox.x + previewBox.width - 1);
  // The actions sit in the panel header, above the tabs.
  expect(archiveBox.y).toBeLessThan(tabsBox.y);
  await expect(panel.getByText(/^(Idle|Running|Paused|Awaiting answer)$/)).toHaveCount(0);
});

test('History shows datetime and recorded reasons newest first', async ({
  page,
}) => {
  await task(page, 8).click();
  await details(page).getByRole('tab', { name: /^History/ }).click();
  const history = details(page).getByRole('tabpanel').getByRole('list');
  await expect(history.getByRole('listitem')).toHaveText([
    /^10\/02 09:48Moved task from Doing to Done.$/,
    /^10\/01 16:30Moved task from Todo to Doing.$/,
    /^10\/01 16:00Created task in Todo.$/,
  ]);
  await expect(history.getByRole('img')).toHaveCount(0);
  await expect(history.getByText('Created task in Todo.', { exact: true })).toHaveCount(1);
  await expect(details(page).getByRole('tab', { name: 'History 3' })).toHaveAttribute('aria-selected', 'true');

  // Another card opens on the description again.
  await task(page, 14).click();
  await expect(details(page).getByRole('tab', { name: 'Description' })).toHaveAttribute('aria-selected', 'true');
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(history.getByRole('listitem')).toHaveText([/^10\/02 03:00Created task in Todo.$/]);
});

test('selecting another task switches the panel, and Close details clears it', async ({ page }) => {
  const panel = details(page);
  await task(page, 8).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Initialize the board');

  await task(page, 9).click();
  await expect(panel.getByRole('heading', { level: 2 })).toHaveText('Return the task list as JSON');
  await expect(task(page, 8)).toHaveAttribute('aria-current', 'false');
  await expect(task(page, 9)).toHaveAttribute('aria-current', 'true');

  await panel.getByRole('button', { name: 'Close details' }).click();
  await expect(panel).toContainText('Select a task to see its details.');
  await expect(task(page, 9)).toHaveAttribute('aria-current', 'false');
  await expect(panel.getByRole('heading', { level: 2 })).toHaveCount(0);
});

test('opening, switching, and closing the panel never moves the board', async ({ page }) => {
  const board = page.getByRole('main');
  const probes = [11, 12, 14, 9];
  const measure = async () => ({
    board: await board.boundingBox(),
    tasks: await Promise.all(probes.map((id) => task(page, id).boundingBox())),
    todo: await page.getByRole('region', { name: 'Todo' }).boundingBox(),
  });

  const initial = await measure();
  expect(initial.board!.width).toBeGreaterThan(0);

  for (const id of [11, 12, 8]) {
    await task(page, id).click();
    await expect(task(page, id)).toHaveAttribute('aria-current', 'true');
    expect(await measure()).toEqual(initial);
  }
  await details(page).getByRole('button', { name: 'Close details' }).click();
  await expect(details(page)).toContainText('Select a task to see its details.');
  expect(await measure()).toEqual(initial);
});

test('the task grips never take keyboard focus', async ({ page }) => {
  // The Pending card's answer button joins the tab order (one stop); grips stay out of it.
  await page.locator('body').click({ position: { x: 2, y: 2 } });
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  const visited: string[] = [];
  for (let step = 0; step < 15; step++) {
    await page.keyboard.press('Tab');
    visited.push(
      await page.evaluate(() => {
        const active = document.activeElement as HTMLElement;
        const taskId = (active.textContent ?? '').match(/^#\d+/)?.[0];
        return `${active.tagName} ${active.getAttribute('aria-label') ?? taskId ?? active.textContent}`;
      }),
    );
  }
  expect(visited).toEqual([
    'BUTTON agent-board',
    // The version filter is a menu in the header, after the project's name.
    'BUTTON Version filter: All',
    'BUTTON Ask AI',
    // Docs, Epics, Archive and Settings are in one menu at the right end.
    'BUTTON Menu',
    // The Messages band comes before the lanes; each count and the list button open the list.
    "BUTTON AI's questions 1",
    'BUTTON Your requests 0',
    'BUTTON Questions & requests',
    'DIV #14',
    'DIV #15',
    'DIV #16',
    'DIV #11',
    'DIV #12',
    'BUTTON Answer the question',
    'DIV #13',
    'BUTTON Archive completed tasks',
  ]);

  // The detail panel exposes its header actions, close, and the selected tab; the grip itself never receives focus.
  await task(page, 8).click();
  const headerActions = details(page).getByRole('toolbar', { name: 'Task actions' }).getByRole('button');
  const actionCount = await headerActions.count();
  for (let index = 0; index < actionCount; index += 1) {
    await page.keyboard.press('Tab');
    await expect(headerActions.nth(index)).toBeFocused();
  }
  await page.keyboard.press('Tab');
  await expect(details(page).getByRole('button', { name: 'Close details' })).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(details(page).getByRole('tab', { name: 'Description' })).toBeFocused();

  // Interactive controls can be focused, while icon grips are never independent tab stops.
  const focusable = await page.evaluate(() =>
    [...document.querySelectorAll<HTMLElement>('a[href], button, input, select, textarea, [tabindex]')]
      .filter((element) => element.tabIndex >= 0 && !element.matches(':disabled'))
      .map((element) => (element.textContent ?? '').trim().slice(0, 3) || element.getAttribute('aria-label')),
  );
  // Header actions (switcher, Ask AI, the menu), the release version, the band's two counts and its button, eight
  // cards, the Pending card's answer button, Archive completed tasks, four detail controls.
  expect(focusable).toHaveLength(3 + 1 + 3 + 8 + 1 + 1 + 4);
  expect(await page.locator('.grip').evaluateAll((elements) => elements.every((element) => (element as HTMLElement).tabIndex < 0))).toBe(true);
});

test('a clicked tab shows its whole page in the panel, not part of the one beside it', async ({ page }) => {
  await task(page, 13).click();
  const panel = details(page);
  const strip = panel.locator('.detail__pages');
  for (const name of ['Conditions', 'History', 'Description']) {
    await panel.getByRole('tab', { name: new RegExp(`^${name}`) }).click();
    const shown = panel.getByRole('tabpanel');
    await expect
      .poll(async () => {
        const [a, b] = [await strip.boundingBox(), await shown.boundingBox()];
        return a && b ? Math.round(Math.abs(a.x - b.x)) : -1;
      })
      .toBe(0);
  }
});
