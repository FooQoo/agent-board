import { writeFileSync } from 'node:fs';
import { alphaFixture, betaFixture, cliOk, projectId, restoreProject } from '../../helpers/cli';
import { expect, test as base } from '../../helpers/own-serve';

// A result link opens the phone task detail on the delivered result: `/?project=<id>&task=<n>&result=<version>`.
// An iPhone-sized touch screen; the CLI, the server and the browser are real. Each test has a data area and a serve of
// its own with the backup project `Alpha`. Its task 1 has a first text-only result, then a final one with a capture
// and a link that exists only on the PC.
const test = base.extend<{ alpha: string }>({
  alpha: async ({ ownServe }, use, testInfo) => {
    const { home } = ownServe;
    restoreProject('Alpha', alphaFixture, home, ownServe.url);
    const image = testInfo.outputPath('capture.png');
    writeFileSync(
      image,
      Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==', 'base64'),
    );
    cliOk('Alpha', ['result', 'add', '1', '--summary=First draft of the notes is written.', '--actor', 'ai'], home);
    cliOk(
      'Alpha',
      ['result', 'add', '1', '--summary=The notes are final; the full report is on the PC.', '--file', image, '--link', 'outputs/release-notes/report.html', '--final', '--actor', 'ai'],
      home,
    );
    await use(projectId('Alpha', home));
  },
});

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

const linkTo = (project: string, task: number, version: number) => `/?project=${project}&task=${task}&result=${version}`;

test('a link to a result with an image opens it directly, even from another project', async ({ page, ownServe, alpha }) => {
  // The phone was showing another project.
  restoreProject('Beta', betaFixture, ownServe.home, ownServe.url);
  await page.goto(`/?project=${projectId('Beta', ownServe.home)}`);
  await expect(page).toHaveTitle('Beta - Agent Board');

  await page.goto(linkTo(alpha, 1, 2));
  await expect(page).toHaveTitle('Alpha - Agent Board');
  const drawer = page.getByRole('dialog');
  await expect(drawer).toBeVisible();
  await expect(drawer.getByRole('tab', { name: 'Results' })).toHaveAttribute('aria-selected', 'true');
  // A result is a block with no role; it carries its version and whether the link focused it.
  const target = drawer.locator('[data-result-version="2"]');
  await expect(target).toHaveAttribute('data-focused', 'true');
  await expect(target).toContainText('Final');
  await expect(target).toContainText('The notes are final');
  await expect(target).toContainText('outputs/release-notes/report.html');
  await expect(target.locator('img')).toBeVisible();
  expect(await target.locator('img').evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
  // The older result is listed below the newest one.
  const versions = await drawer.locator('[data-result-version]').evaluateAll((items) => items.map((item) => item.getAttribute('data-result-version')));
  expect(versions).toEqual(['2', '1']);
  // The picture opens larger.
  await target.getByRole('button', { name: /Enlarge/ }).click();
  await expect(page.getByRole('dialog').last().locator('img')).toBeVisible();
});

test('a link to a text-only result shows its summary and highlights that version', async ({ page, alpha }) => {
  await page.goto(linkTo(alpha, 1, 1));
  const drawer = page.getByRole('dialog');
  const target = drawer.locator('[data-result-version="1"]');
  await expect(target).toHaveAttribute('data-focused', 'true');
  await expect(target).toContainText('In progress');
  await expect(target).toContainText('First draft of the notes is written.');
  await expect(target.locator('img')).toHaveCount(0);
  await expect(drawer.locator('[data-result-version="2"]')).not.toHaveAttribute('data-focused', 'true');
});

test('closing the drawer takes the link out of the address, and a damaged link opens the plain board', async ({ page, alpha }) => {
  await page.goto(linkTo(alpha, 1, 2));
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => new URL(page.url()).searchParams.get('task')).toBeNull();
  expect(new URL(page.url()).searchParams.get('project')).toBe(alpha);

  await page.goto(`/?project=${alpha}&task=abc&result=2`);
  await expect(page).toHaveTitle('Alpha - Agent Board');
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('a history link opens the card on its History tab', async ({ page, alpha }) => {
  await page.goto(`/?project=${alpha}&task=1&tab=history`);
  const drawer = page.getByRole('dialog');
  await expect(drawer).toBeVisible();
  await expect(drawer.getByRole('tab', { name: 'History' })).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect.poll(() => new URL(page.url()).searchParams.get('tab')).toBeNull();
  expect(new URL(page.url()).searchParams.get('task')).toBeNull();
});

test('a question link opens that question, and a question that is gone opens the card', async ({ page, ownServe, alpha }) => {
  const asked = cliOk(
    'Alpha',
    ['message', 'ask', '--actor', 'ai', '--no-wait', '--kind', 'decision', '--task', '1', '--questions-json', JSON.stringify({ questions: [{ body: 'Which title should the notes use?' }] })],
    ownServe.home,
  );
  const id = /Q-\d+/.exec(`${asked.stdout}${asked.stderr}`)?.[0];
  expect(id).toBeTruthy();
  // The board lists a new question once its index has caught up; a link opened before that shows the card instead.
  await expect
    .poll(async () => {
      const response = await fetch(`${ownServe.url}api/projects/${alpha}/summary`);
      const tasks = ((await response.json()) as { tasks: { id: number; openQuestionIds: string[] }[] }).tasks;
      return tasks.find((task) => task.id === 1)?.openQuestionIds.includes(id as string);
    })
    .toBe(true);
  await page.goto(`/?project=${alpha}&task=1&question=${id}`);
  await expect(page.getByRole('dialog')).toContainText('Which title should the notes use?');

  await page.goto(`/?project=${alpha}&task=1&question=Q-999`);
  await expect(page.getByRole('dialog').getByRole('tab', { name: 'Results' })).toBeVisible();
});
