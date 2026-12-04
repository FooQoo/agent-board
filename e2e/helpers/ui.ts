import { expect, type Locator, type Page } from '@playwright/test';
import { cliOk, mainHome, mainOrigin, mainProject, projectId } from './cli';

/**
 * The Markdown of the rich editor (ProseMirror), rebuilt from its blocks: headings get their `#` marks, list items
 * their `-` (or `- [ ]` / `- [x]` for task items), and every other block is its text. Blocks are separated by a
 * blank line, as the saved Markdown is. Milkdown wraps list items in extra elements, so items are found by their
 * `li` and only the outermost ones count.
 */
export async function editorValue(editor: Locator): Promise<string> {
  return editor.first().evaluate((root) => {
    const text = (element: Element) => (element.textContent ?? '').replace(/\u200b/g, '');
    const listItems = (list: Element) =>
      Array.from(list.querySelectorAll('li'))
        .filter((item) => item.parentElement?.closest('li') === null || item.parentElement?.closest('li') === undefined)
        .filter((item) => item.closest('ul, ol') === list)
        .map((item) => {
          const label = item.querySelector('.label');
          const mark = label ? (label.classList.contains('checked') ? '- [x] ' : '- [ ] ') : '- ';
          const own = Array.from(item.childNodes).filter((node) => !(node instanceof Element && node.matches('.label-wrapper, ul, ol')));
          return mark + own.map((node) => (node.textContent ?? '').replace(/\u200b/g, '')).join('').trim();
        });
    const blocks: string[] = [];
    for (const element of Array.from(root.children)) {
      if (element.classList.contains('prosemirror-virtual-cursor')) continue;
      const heading = /^H([1-6])$/.exec(element.tagName);
      if (heading) blocks.push(`${'#'.repeat(Number(heading[1]))} ${text(element)}`);
      else if (element.tagName === 'UL' || element.tagName === 'OL') blocks.push(listItems(element).join('\n'));
      else if (text(element).trim() !== '') blocks.push(text(element));
    }
    return blocks.join('\n\n');
  });
}

/** The request of a pending card, above the tabs of the details, where an answer is typed in place. */
export function decisionRequest(details: Locator, name = 'The agent is waiting for your answer'): Locator {
  return details.getByRole('region', { name });
}

/** Wait for the board to show it is in sync, so the page is ready to use. */
export async function waitForSync(page: Page): Promise<void> {
  await page.getByRole('contentinfo').getByRole('status').filter({ hasText: /^(Synced|同期済み)/ }).waitFor();
}

/** What the serve's Summary says of one card: its status and the versions of its document and history. */
export async function servedCard(id: number): Promise<{ taskStatus: string; document: string; history: string }> {
  const response = await fetch(`${mainOrigin()}/api/projects/${projectId(mainProject, mainHome())}/summary`);
  const summary = (await response.json()) as {
    tasks: { id: number; taskStatus: string; detailVersions: { document: string; history: string } }[];
  };
  const card = summary.tasks.find((task) => task.id === id);
  if (!card) throw new Error(`the Summary lists no card ${id}`);
  return { taskStatus: card.taskStatus, ...card.detailVersions };
}

/**
 * Wait until the serve has noticed what the CLI just wrote to a card. The serve answers from an index its file
 * watcher updates 200 ms after a write, so a page that loads before then reads the old card and is told of the
 * change by the stream after it has opened the task: the document is then read twice, legitimately. `before` is
 * what `servedCard` returned before the CLI ran; the card is noticed once its history version has moved and
 * it has the expected status, which it has only after the last write.
 */
export async function waitForServedChange(
  id: number,
  before: Awaited<ReturnType<typeof servedCard>>,
  taskStatus: string,
): Promise<void> {
  await expect
    .poll(async () => {
      const now = await servedCard(id);
      return now.taskStatus === taskStatus && now.history !== before.history;
    })
    .toBe(true);
}

/**
 * Wait until a card dropped with the mouse has finished its drop. After the pointer is released, the drag
 * library animates the card back into place for a few hundred milliseconds. The card loses `card--dragging` as
 * the animation starts, but the drag only ends when it finishes. Until then the whole page is `user-select: none`,
 * any text selection is removed as soon as it is made, and the card still carries `data-dnd-dragging`. Text
 * typed into a dialog during that time can be lost, so wait for the attribute to go.
 */
export async function waitForDrop(page: Page): Promise<void> {
  await expect(page.locator('[data-dnd-dragging]')).toHaveCount(0);
}

/** What both the serve's Summary and the CLI's `ls --json` say of a card. */
interface CardRow {
  id: number;
  title: string;
  taskStatus: string;
  agentStatus: string;
  position: number;
  epicId: string | null;
  awaitingAnswer: boolean;
  openQuestionIds: string[];
  updatedAt: string;
  archivedAt?: string | null;
}

const rowKey = (row: CardRow) =>
  [row.id, row.title, row.taskStatus, row.agentStatus, row.position, row.epicId, row.awaitingAnswer, row.openQuestionIds.join(','), row.updatedAt].join('|');

/** The serve and the project a page shows. A spec with a serve of its own passes it; the default is the main serve. */
export interface BoardTarget {
  origin: string;
  project: string;
  home: string;
}

/**
 * Whether the serve's Summary shows what the files hold. The CLI reads the files and the serve answers from
 * an index its watcher updates, so the two agree once the serve has noticed every write. Every card the files hold
 * outside the archive is in the Summary with the same fields, and the Summary lists no card the files lack.
 */
async function serveShowsFiles(target: BoardTarget): Promise<boolean> {
  const response = await fetch(`${target.origin}/api/projects/${projectId(target.project, target.home)}/summary`);
  const served = ((await response.json()) as { tasks: CardRow[] }).tasks;
  const held = (JSON.parse(cliOk(target.project, ['ls', '--json'], target.home).stdout) as { tasks: CardRow[] }).tasks;
  // An archived card is left out of the Summary; the CLI may or may not list it, so it counts only when the Summary has it.
  const servedByCard = new Map(served.map((row) => [row.id, rowKey(row)]));
  const heldByCard = new Map(held.filter((row) => !row.archivedAt || servedByCard.has(row.id)).map((row) => [row.id, rowKey(row)]));
  return servedByCard.size === heldByCard.size && [...heldByCard].every(([id, key]) => servedByCard.get(id) === key);
}

/**
 * Read the board again after the files under it were replaced. The serve answers from an index its file watcher
 * updates, so a page opened right after the CLI wrote could read the board as it was before. The wait is on a
 * condition: the serve's Summary matches what the CLI reads from the files (`serveShowsFiles`). Then the page is
 * loaded again, because the page holds the stream's updates back while a drawer or a dialog is open and the PC
 * board has no refresh button. Any open drawer or dialog closes.
 */
export async function readBoardAfterReset(
  page: Page,
  target: BoardTarget = { origin: mainOrigin(), project: mainProject, home: mainHome() },
): Promise<void> {
  await expect.poll(() => serveShowsFiles(target), { message: 'the serve shows the cards the files hold' }).toBe(true);
  await page.reload();
  await waitForSync(page);
}

/**
 * Read a value until two reads in a row agree, and return it. This is how a spec waits for something that moves
 * and then rests, such as a sheet that slides in, a box the layout pushes down, or a counter that follows typing:
 * it waits for the end of the movement, not for a time. The reads are as far apart as `expect.poll` puts them.
 * A value is compared by its JSON text, so a box or a list can be read directly.
 */
export async function waitUntilStable<T>(read: () => Promise<T> | T): Promise<T> {
  let previous: { text: string; value: T } | undefined;
  await expect
    .poll(async () => {
      const value = await read();
      const text = JSON.stringify(value) ?? 'undefined';
      const same = previous?.text === text;
      previous = { text, value };
      return same;
    })
    .toBe(true);
  return previous!.value;
}

/** The box of an element once it has stopped moving (a slide-in, or a band above it that pushes it down). */
export async function settledBox(locator: Locator): Promise<{ x: number; y: number; width: number; height: number }> {
  const box = await waitUntilStable(() => locator.boundingBox());
  if (!box) throw new Error('the element has no box');
  return box;
}

/** Let the page draw what it has just been told to: resolves after two animation frames, not after a time. */
export async function afterRender(page: Page): Promise<void> {
  await page.evaluate(() => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
}

/** Wait until the serve's Summary lists a card, so a reload the serve ran after a write is known to have happened. */
export async function waitForServedCard(id: number): Promise<void> {
  await expect.poll(() => servedCard(id).then(() => true, () => false)).toBe(true);
}

/**
 * Let in a change made while a drawer or a dialog is open. The page holds the stream's updates back
 * while one is open and applies them 3 seconds after the last one closes, as a person sees it: `close`
 * closes the panel, then `check` is retried until the board shows the change.
 */
export async function closeForUpdates(close: () => Promise<void>, check: () => Promise<void>): Promise<void> {
  await close();
  await expect(check).toPass({ timeout: 15_000 });
}

/**
 * Put Markdown into the rich editor the way a paste does. Typing a whole TASK.md body key by key mangles its
 * checklist lines, so a body with several blocks is pasted as plain text, which the editor parses as Markdown.
 */
export async function pasteMarkdown(editor: Locator, markdown: string): Promise<void> {
  await editor.click();
  await editor.evaluate((element, text) => {
    const data = new DataTransfer();
    data.setData('text/plain', text);
    element.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  }, markdown);
}

/**
 * Opens the PC header's menu and returns it. Docs, Epics, Archive and Settings live in it, so a spec that
 * used to click one of those header buttons opens the menu first.
 */
export async function openHeaderMenu(page: Page): Promise<Locator> {
  await page.getByRole('banner').getByRole('button', { name: /^(Menu|メニュー)$/ }).click();
  const menu = page.getByRole('menu');
  await expect(menu).toBeVisible();
  return menu;
}

const HEADER_ITEM_CLASS: Record<string, string> = {
  Docs: 'docs',
  ドキュメント: 'docs',
  Epics: 'epics',
  エピック: 'epics',
  Archive: 'archive',
  アーカイブ: 'archive',
  Settings: 'settings',
  設定: 'settings',
};

/**
 * Chooses one item of the PC header's menu, by its English or Japanese name. The item is found by its stable
 * `header__<name>` class, so the same call works in either language.
 */
export async function openHeaderItem(page: Page, name: string): Promise<void> {
  const key = HEADER_ITEM_CLASS[name];
  if (!key) throw new Error(`not a header menu item: ${name}`);
  const menu = await openHeaderMenu(page);
  await menu.locator(`.header__${key}`).click();
}
