import { expect, type Locator, type Page } from '@playwright/test';
import { mainHome, mainOrigin, mainProject, projectId } from './cli';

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

/**
 * Read the board again after the files under it were replaced. The server notices a changed file
 * 200 ms later, so the first read of a page opened right after the CLI wrote may predate the change,
 * and the page holds the stream's updates back while a drawer or a dialog is open and for 3 seconds
 * after. The PC board has no refresh button, so the page is loaded again once the server has seen
 * the change. Any open drawer or dialog closes.
 */
export async function readBoardAfterReset(page: Page): Promise<void> {
  await page.waitForTimeout(500);
  await page.reload();
  await waitForSync(page);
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
