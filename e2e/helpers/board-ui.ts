import { expect, type Locator, type Page } from '@playwright/test';
import { listTasks, mainProject, resetBoard } from './cli';
import { readBoardAfterReset, settledBox, waitForDrop, waitForSync } from './ui';

export type LaneName = 'Backlog' | 'Todo' | 'Doing' | 'Done';

/** A lane of the PC board, by its name. */
export const lane = (page: Page, name: LaneName): Locator => page.getByRole('region', { name });

/** The card buttons of a lane: a card's name starts with its ID (`#14 User ...`). */
export const cards = (page: Page, name: LaneName): Locator => lane(page, name).getByRole('button', { name: /^#\d+(?!\d)/ });

/** One card button of a lane, picked by its ID or by a part of its title. */
export const card = (page: Page, name: LaneName, which: number | RegExp): Locator =>
  lane(page, name).getByRole('button', { name: typeof which === 'number' ? new RegExp(`^#${which}(?!\\d)`) : which });

/** The IDs of the cards a lane shows, from the top. */
export async function cardIds(page: Page, name: LaneName): Promise<number[]> {
  // The ID has an element of its own: the text that follows it (such as the acceptance count) starts with a digit too.
  const texts = await cards(page, name).evaluateAll((nodes) => nodes.map((node) => node.querySelector('.card__id')?.textContent ?? ''));
  return texts.map((text) => Number(/^#(\d+)/.exec(text.trim())?.[1]));
}

/** The task count a lane header shows. */
export const laneCount = (page: Page, name: LaneName, count: number): Locator =>
  lane(page, name).getByText(String(count), { exact: true });

/** The short notice at the top of the screen. It is a status whose only button reads "... - Tap to dismiss". */
export const notice = (page: Page, text?: string | RegExp): Locator =>
  page.getByRole('status').filter({ has: page.getByRole('button', { name: /Tap to dismiss$/ }), hasText: text });

/** The lane a card is in, read from the files, as the CLI sees it. */
export const laneOf = (id: number): string | undefined => listTasks(mainProject).find((task) => task.id === id)?.taskStatus;

/** Press a mouse on `source` and move it to `target`'s centre and down by `offset` px, without releasing. */
export async function grabAndMoveTo(page: Page, source: Locator, target: Locator, offset = 200): Promise<void> {
  // hover scrolls the card into view and, unlike scrollIntoViewIfNeeded, retries when the board renders it again.
  await source.hover();
  const from = await settledBox(source);
  const to = await settledBox(target);
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 20, from.y + from.height / 2 + 20, { steps: 5 });
  await page.mouse.move(to.x + to.width / 2, to.y + offset, { steps: 15 });
}

/** Drag a card onto a lane and drop it there. */
export async function dragCardToLane(page: Page, source: Locator, target: Locator): Promise<void> {
  await grabAndMoveTo(page, source, target);
  await page.mouse.up();
  await waitForDrop(page);
}

/** Drag a card onto another card of the same lane: `below` drops it under the target, otherwise above it. */
export async function dragCardOnto(page: Page, source: Locator, target: Locator, below: boolean): Promise<void> {
  await source.hover();
  const from = await settledBox(source);
  const to = await settledBox(target);
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2 + 16, from.y + from.height / 2 + 8, { steps: 4 });
  await page.mouse.move(to.x + to.width / 2, to.y + (below ? to.height * 0.75 : to.height * 0.25), { steps: 12 });
  await page.mouse.up();
  await waitForDrop(page);
}

/** Holds every request that matches `url` until `release()` is called, so a test sees the screen before the server answers. */
export async function holdRequests(page: Page, url: RegExp): Promise<{ release: () => void; seen: string[] }> {
  let release: () => void = () => {};
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  const seen: string[] = [];
  await page.route(url, async (route) => {
    seen.push(route.request().url());
    await gate;
    await route.continue();
  });
  return { release, seen };
}

/** Wait until the board shows the given card in the lane. */
export async function expectInLane(page: Page, name: LaneName, which: number | RegExp): Promise<void> {
  await expect(card(page, name, which)).toBeVisible();
}

/** The phone screen's bottom bar: Board, Lamp, Archive, and Settings. */
export const phoneBar = (page: Page): Locator =>
  page.getByRole('navigation', { name: /^(Main navigation|主なナビゲーション)$/ });

/**
 * Put the main project back to the board fixture and open it, so no test sees the board of the test before.
 * On a phone-width window the screen has no status footer to wait on, so the wait is on the bottom bar.
 */
export async function openFreshBoard(page: Page): Promise<void> {
  resetBoard(mainProject);
  await page.goto('/');
  if ((page.viewportSize()?.width ?? 1280) < 768) {
    await phoneBar(page).waitFor();
    return;
  }
  await waitForSync(page);
  await readBoardAfterReset(page);
}
