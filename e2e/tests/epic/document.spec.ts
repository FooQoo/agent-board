import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { cliCatalogOk, cliOk, projectId, workspace } from '../../helpers/cli';
import { expect, test as base, type Page } from '../../helpers/own-serve';
import { setPreferences } from '../../helpers/preferences';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// Each epic keeps its details in EPIC.md. The real server leaves the files as they are, and the page shows the
// details, the cards in wave order, and the Markdown image, and keeps an edit across a restart. Every test runs on its
// own temporary data area and on a serve of its own (helpers/own-serve.ts).

const PROJECT = 'Epic documents';
// A 1x1 PNG, registered as an image of the epic ALPHA.
const IMAGE_ID = 'd0eaa3a97cb774126c749c5e72006448';
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  'base64',
);

const DOC_ALPHA = `---\nwaves: [3, 1, 2]\n---\n\n# Alpha document\n\nAlpha text.\n\n![alpha picture](assets/${IMAGE_ID}.png)\n`;
const DOC_BETA = `---\nwaves: [5, 4]\n---\n\n# Beta document\n\nBeta text.\n`;
// An epic whose document is empty.
const DOC_GAMMA = '';

interface Fixture {
  home: string;
  folder: string;
  alpha: string;
  beta: string;
  gamma: string;
}

/**
 * Three epics (a document with waves and an image, one with waves, an empty one), five cards spread over two epics,
 * and one card with no epic, built with the real CLI in the test's data area; the documents are then written straight
 * to each EPIC.md. The serve is restarted afterwards, so that it reads what was written.
 */
const test = base.extend<{ data: Fixture }>({
  data: async ({ ownServe }, use) => {
    const home = ownServe.home;
    cliCatalogOk(['project', 'create', PROJECT], home);
    const folder = workspace(PROJECT, home).folder;
    const epics = path.join(folder, 'epics');
    for (const [id, name] of [['ALPHA', 'Alpha epic'], ['BETA', 'Beta epic'], ['GAMMA', 'Gamma epic']]) {
      cliOk(PROJECT, ['epic', 'add', id, '--name', name, '--color', '#7C3AED', '--actor', 'human'], home);
    }
    // Cards 1-3 in ALPHA, 4-5 in BETA, 6 without an epic.
    for (const [index, epic] of [['1', 'ALPHA'], ['2', 'ALPHA'], ['3', 'ALPHA'], ['4', 'BETA'], ['5', 'BETA']]) {
      cliOk(PROJECT, ['add', `Card ${index}`, '--assignee', 'ai', '--actor', 'human', '--epic', epic], home);
    }
    cliOk(PROJECT, ['add', 'Card 6', '--assignee', 'ai', '--actor', 'human'], home);

    // The image of ALPHA: the file in assets/ and its entry in epic.json.
    mkdirSync(path.join(epics, 'ALPHA', 'assets'), { recursive: true });
    writeFileSync(path.join(epics, 'ALPHA', 'assets', `${IMAGE_ID}.png`), PNG);
    const metaFile = path.join(epics, 'ALPHA', 'epic.json');
    const meta = JSON.parse(readFileSync(metaFile, 'utf8'));
    meta.attachments = [{ id: IMAGE_ID, name: 'alpha.png', mediaType: 'image/png', size: PNG.length, createdAt: '2026-10-20T02:00:16Z' }];
    writeFileSync(metaFile, `${JSON.stringify(meta, null, 2)}\n`);

    const alpha = path.join(epics, 'ALPHA');
    const beta = path.join(epics, 'BETA');
    const gamma = path.join(epics, 'GAMMA');
    for (const [dir, text] of [[alpha, DOC_ALPHA], [beta, DOC_BETA], [gamma, DOC_GAMMA]]) {
      writeFileSync(path.join(dir, 'EPIC.md'), text);
    }
    await ownServe.restart();
    await use({ home, folder, alpha, beta, gamma });
  },
});

const dialogOf = (page: Page) => page.getByRole('dialog', { name: /Epic preview/ });
const url = (home: string) => `/?project=${projectId(PROJECT, home)}`;
/** The epic label on a card is a data attribute; it has no accessible name of its own. */
const label = (page: Page, id: string) => page.locator(`[data-epic-label="${id}"]`).first();
/** The rows of the progress table. A row has no name of its own, so it is found by its task attribute. */
const rows = (page: Page) => dialogOf(page).getByRole('list', { name: 'Progress' }).locator('[data-task-id]');

const json = (home: string, args: string[]) => JSON.parse(cliOk(PROJECT, args, home).stdout);

test('starting and restarting the server keeps every byte of each EPIC.md, the card membership, and the image', async ({ data, ownServe }) => {
  const read = (file: string) => readFileSync(file);
  const before = { alpha: read(path.join(data.alpha, 'EPIC.md')), beta: read(path.join(data.beta, 'EPIC.md')) };
  const epicJson = Object.fromEntries(['ALPHA', 'BETA', 'GAMMA'].map((id) => [id, readFileSync(path.join(data.folder, 'epics', id, 'epic.json'), 'utf8')]));
  const taskJson = Object.fromEntries([1, 2, 3, 4, 5, 6].map((id) => [id, readFileSync(path.join(data.folder, 'tasks', String(id), 'task.json'), 'utf8')]));

  await ownServe.restart();

  expect(read(path.join(data.alpha, 'EPIC.md')).equals(before.alpha)).toBe(true);
  expect(read(path.join(data.beta, 'EPIC.md')).equals(before.beta)).toBe(true);
  expect(read(path.join(data.gamma, 'EPIC.md')).length).toBe(0);
  // The image file and the metadata are untouched; the epic folder holds no leftover file.
  expect(read(path.join(data.alpha, 'assets', `${IMAGE_ID}.png`)).equals(PNG)).toBe(true);
  expect(readdirSync(data.alpha).sort()).toEqual(['EPIC.md', 'assets', 'epic.json']);
  for (const id of ['ALPHA', 'BETA', 'GAMMA']) {
    expect(readFileSync(path.join(data.folder, 'epics', id, 'epic.json'), 'utf8')).toBe(epicJson[id]);
  }
  // The card side keeps the membership: task.json is unchanged and the epic stores no list of cards.
  for (const id of [1, 2, 3, 4, 5, 6]) {
    expect(readFileSync(path.join(data.folder, 'tasks', String(id), 'task.json'), 'utf8')).toBe(taskJson[id]);
  }
  const tasks = json(data.home, ['ls', '--json']).tasks as { id: number; epicId: string | null }[];
  expect(tasks.map(({ id, epicId }) => [id, epicId])).toEqual([[1, 'ALPHA'], [2, 'ALPHA'], [3, 'ALPHA'], [4, 'BETA'], [5, 'BETA'], [6, null]]);
});

test('the epic list shows the details of an epic, and an empty document reads as an empty state', async ({ page, data }) => {
  await page.goto(url(data.home));
  await waitForSync(page);
  await openHeaderItem(page, 'Epics');
  await page.getByRole('button', { name: /Gamma epic/ }).first().click();
  await expect(page.getByText('No epic details yet')).toBeVisible();
  await page.getByRole('button', { name: /Alpha epic/ }).first().click();
  await expect(page.getByRole('heading', { level: 1, name: 'Alpha document' })).toBeVisible();
});

test('the epic dialog shows the details with its cards in wave order and the Markdown image; an edited document survives a restart', async ({ page, data, ownServe }) => {
  await page.goto(url(data.home));
  await waitForSync(page);
  await expect(label(page, 'ALPHA')).toBeVisible();
  await label(page, 'ALPHA').click();
  const dialog = dialogOf(page);
  await expect(dialog).toBeVisible();
  const editor = dialog.getByRole('textbox', { name: 'Epic details (Markdown)' });
  await expect(editor.getByRole('heading', { level: 1, name: 'Alpha document' })).toBeVisible();
  await expect(editor).toContainText('Alpha text.');
  const picture = editor.getByRole('img', { name: 'alpha picture' });
  await expect.poll(() => picture.evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
  await expect(rows(page)).toHaveCount(3);
  await expect(rows(page).nth(0)).toContainText('#3');
  await expect(rows(page).nth(0).getByRole('button', { name: 'Card 3' })).toBeVisible();
  await expect(rows(page).nth(1)).toContainText('#1');
  await expect(rows(page).nth(2)).toContainText('#2');
  // Cards of another epic, and the card with no epic, are not listed.
  await expect(dialog.getByRole('button', { name: 'Card 4' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Card 6' })).toHaveCount(0);

  // Edit the document and save.
  await editor.getByText('Alpha text.').click();
  await page.keyboard.press('End');
  await page.keyboard.type(' Edited in the page.');
  await expect(dialog.getByRole('button', { name: 'Save', exact: true })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await expect.poll(() => json(data.home, ['epic', 'show', 'ALPHA', '--json']).epic.body).toContain('Alpha text. Edited in the page.');
  const saved = json(data.home, ['epic', 'show', 'ALPHA', '--json']).epic;
  expect(saved.body).toContain(`assets/${IMAGE_ID}.png`);
  expect(saved.waves).toEqual([[3], [1], [2]]);
  expect(readFileSync(path.join(data.alpha, 'EPIC.md'), 'utf8')).toContain('Edited in the page.');

  // Restart the server and open the page again: the edit, the order, and the picture are still there.
  await ownServe.restart();
  await page.reload();
  await waitForSync(page);
  await label(page, 'ALPHA').click();
  await expect(dialog).toBeVisible();
  await expect(editor).toContainText('Alpha text. Edited in the page.');
  await expect.poll(() => editor.getByRole('img', { name: 'alpha picture' }).evaluate((img: HTMLImageElement) => img.naturalWidth)).toBeGreaterThan(0);
  await expect(rows(page)).toHaveCount(3);
  await expect(rows(page).nth(0)).toContainText('#3');
  await expect(rows(page).nth(1)).toContainText('#1');
  await expect(rows(page).nth(2)).toContainText('#2');
});

test('the Japanese page labels the epic details', async ({ page, data, ownServe }) => {
  await setPreferences({ locale: 'ja' }, ownServe.url.replace(/\/$/, ''));
  await page.goto(url(data.home));
  await label(page, 'ALPHA').waitFor();
  await label(page, 'ALPHA').click();
  const dialog = page.getByRole('dialog').filter({ has: page.getByRole('textbox', { name: 'エピックの詳細 (Markdown)' }) });
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: '閉じる', exact: true }).first().click();

  await openHeaderItem(page, 'エピック');
  await page.getByRole('button', { name: /Gamma epic/ }).first().click();
  await expect(page.getByText('エピックの詳細はまだありません')).toBeVisible();
});
