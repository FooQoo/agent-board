import { mainProject, resetBoard } from '../../helpers/cli';
import { stubArchivePages } from '../../helpers/archive-pages';
import { phoneBar } from '../../helpers/board-ui';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { openHeaderItem, waitForSync, waitUntilStable } from '../../helpers/ui';

// The archive list reads 50 tasks at a time and reads the next page as the list comes to its end: the PC list when the
// last row comes into view, the phone's sheet as it scrolls. The server's paging is tested in Rust; here the reads
// are answered with 130 synthetic tasks (helpers/archive-pages.ts). The same two tests run at each screen width.

const TOTAL = 130;

interface Screen {
  /** Opens the archive of the reset board and returns the list's rows. */
  open: (page: Page) => Promise<Locator>;
  /** Scrolls the list to its bottom. */
  scrollToBottom: (page: Page) => Promise<void>;
  /** The card number a row shows. */
  idOf: (row: Locator) => Promise<number>;
  /** Where the end notice and the retry button are. */
  scope: (page: Page) => Locator;
  retry: (scope: Locator) => Promise<void>;
}

const pc: Screen = {
  async open(page) {
    await page.goto('/');
    await waitForSync(page);
    await openHeaderItem(page, 'Archive');
    // The list's rows: the pane that scrolls has no name of its own, so it only scopes the rows.
    const rows = page.locator('.list-pane').getByRole('listitem');
    // The footer also shows the count, so the list's own header is found in the main area.
    await expect(page.getByRole('main').getByText(`${TOTAL} archived tasks`)).toBeVisible();
    await expect(rows.first()).toBeVisible();
    return rows;
  },
  scrollToBottom: (page) => page.locator('.list-pane').evaluate((pane) => pane.scrollTo(0, pane.scrollHeight)),
  idOf: async (row) => Number(/^#(\d+)/.exec((await row.textContent()) ?? '')?.[1]),
  scope: (page) => page.locator('body'),
  retry: (scope) => scope.getByRole('button', { name: 'Retry' }).click(),
};

const phone: Screen = {
  async open(page) {
    await page.goto('/');
    await phoneBar(page).waitFor();
    await phoneBar(page).getByRole('button', { name: 'Archived tasks' }).tap();
    // The rows carry their card number in a data attribute, the hook the phone sheet gives them.
    const rows = page.getByRole('dialog', { name: 'Archived tasks' }).locator('[data-archive-row]');
    await expect(rows.first()).toBeVisible();
    return rows;
  },
  // The sheet's list is inside a scrolling body: scroll the nearest ancestor that scrolls.
  scrollToBottom: (page) =>
    page.locator('.archive-sheet__list').evaluate((list) => {
      for (let node = list.parentElement; node; node = node.parentElement) {
        const overflow = getComputedStyle(node).overflowY;
        if ((overflow === 'auto' || overflow === 'scroll') && node.scrollHeight > node.clientHeight) {
          node.scrollTo(0, node.scrollHeight);
          return;
        }
      }
    }),
  idOf: async (row) => Number(await row.getAttribute('data-archive-row')),
  scope: (page) => page.getByRole('dialog', { name: 'Archived tasks' }),
  retry: (scope) => scope.getByRole('button', { name: 'Retry' }).tap(),
};

const screens: [string, Screen, { width: number; height: number }, boolean][] = [
  ['PC', pc, { width: 1280, height: 900 }, false],
  ['phone', phone, { width: 375, height: 812 }, true],
];

for (const [name, screen, viewport, touch] of screens) {
  test.describe(`on the ${name}`, () => {
    test.use({ viewport, hasTouch: touch });

    test.beforeEach(() => {
      resetBoard(mainProject);
    });

    // The end notice is in the DOM as soon as the last page has arrived, which can be before the list has been
    // scrolled over the rows that page added. So the end is reached when the footer is there and the last row, #1,
    // is drawn; keep scrolling until both hold.
    const scrollToEnd = (page: Page, rows: Locator) =>
      expect
        .poll(async () => {
          await screen.scrollToBottom(page);
          const end = await screen.scope(page).getByTestId('archive-end').isVisible();
          return end && (await screen.idOf(rows.last())) === 1;
        })
        .toBe(true);

    test('the list loads the next page as it comes to its end and ends after the last', async ({ page }) => {
      const reads = await stubArchivePages(page, { total: TOTAL });
      const rows = await screen.open(page);
      expect(await screen.idOf(rows.first())).toBe(TOTAL);
      // Only the rows near the viewport are drawn, and only the first page was read.
      expect(await rows.count()).toBeLessThan(50);
      expect(reads.map((read) => read.cursor)).toEqual([null]);

      await scrollToEnd(page, rows);
      expect(reads.map((read) => read.cursor)).toEqual([null, '50', '100']);
      expect(reads.every((read) => read.limit === 50)).toBe(true);
      expect(await screen.idOf(rows.last())).toBe(1);
    });

    test('a failed page shows a retry and reads again only when it is pressed', async ({ page }) => {
      const reads = await stubArchivePages(page, { total: TOTAL, failAt: 50 });
      const rows = await screen.open(page);
      await expect(rows.first()).toBeVisible();

      await expect
        .poll(async () => {
          await screen.scrollToBottom(page);
          return screen.scope(page).getByText('Could not load more archived tasks.').isVisible();
        })
        .toBe(true);
      // It does not ask again by itself: once the reads stop, their number stays where it is.
      const failedReads = await waitUntilStable(() => reads.length);
      expect(reads.length).toBe(failedReads);
      // The rows read so far are still there.
      expect(await rows.count()).toBeGreaterThan(0);

      await screen.retry(screen.scope(page));
      await scrollToEnd(page, rows);
      await expect(screen.scope(page).getByText('Could not load more archived tasks.')).toHaveCount(0);
      expect(await screen.idOf(rows.last())).toBe(1);
    });
  });
}
