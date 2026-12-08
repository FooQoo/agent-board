import { expect, type Locator, type Page } from '@playwright/test';
import {
  cliOk,
  connectFixtureAgent,
  createEmptyProject,
  defaultAcceptanceBody,
  projectId,
  taskBody,
} from './cli';
import { test as base } from './own-serve';
import { settledBox } from './ui';

export * from './own-serve';

// The phone screen: one lane at a time, lane tabs, a card chosen by a long press and slid sideways for its buttons,
// and the bottom bar. These helpers drive it with a real finger (Chrome DevTools Protocol touch events, so Chromium
// only) and seed the cards a spec needs on a data area of its own.

export type PhoneLane = 'backlog' | 'todo' | 'doing' | 'done';

export interface CardSeed {
  title: string;
  lane: PhoneLane;
  /** An epic that already exists in the project (`phone.cli(['epic', 'add', ...])`). */
  epic?: string;
}

export interface TaskView {
  id: number;
  taskStatus: PhoneLane;
  archivedAt: string | null;
  agentStatus: string;
  awaitingAnswer: boolean;
}

export interface PhoneBoard {
  home: string;
  /** The project's name; it is the only project of the data area. */
  project: string;
  /** The project's ID, as the address names it. */
  id: string;
  /** Run an `agboard` command of the project as a person or an agent would. */
  cli(args: string[]): string;
  /** Add the cards in order, put each in its lane, and wait until the serve shows them there. Returns the IDs by title. */
  seed(cards: CardSeed[]): Promise<Record<string, number>>;
  /** The card as the CLI reads it from the files. */
  show(id: number): TaskView;
  /** Open the board's phone screen. `tab` is the lane tab to choose first; the screen starts on Doing. */
  open(page: Page, tab?: 'Backlog' | 'Todo' | 'Doing' | 'Done'): Promise<void>;
}

/**
 * `test` for the phone screen specs: every test gets a data area and a serve of its own (helpers/own-serve.ts) with
 * one project, `Phone`, and no cards, so the lane counts on the tabs are the ones the test seeds.
 */
export const test = base.extend<{ phone: PhoneBoard }>({
  phone: async ({ ownServe }, use) => {
    const home = ownServe.home;
    const project = 'Phone';
    createEmptyProject(home, project);
    const id = projectId(project, home);
    const run = (args: string[]) => cliOk(project, args, home).stdout;
    await use({
      home,
      project,
      id,
      cli: run,
      show: (taskId) => JSON.parse(run(['show', String(taskId), '--json'])).task as TaskView,
      async seed(cards) {
        const ids: Record<string, number> = {};
        for (const { title, lane, epic } of cards) {
          const added = JSON.parse(
            run([
              'add', title, `--desc=${defaultAcceptanceBody}${taskBody(`${title} body.`)}`,
              '--assignee', 'ai', '--actor', 'human', '--json',
              ...(lane === 'backlog' ? ['--backlog'] : []),
              ...(epic ? ['--epic', epic] : []),
            ]),
          ) as { task: { id: number } };
          connectFixtureAgent(home, project);
          ids[title] = added.task.id;
          if (lane === 'doing' || lane === 'done') run(['mv', String(added.task.id), 'doing', '--actor', 'ai', '--reason', 'Start']);
          if (lane === 'done') run(['mv', String(added.task.id), 'done', '--actor', 'human', '--reason', 'Finish']);
        }
        // The serve answers from an index its watcher updates, so a page opened right after the CLI wrote could read
        // the cards as they were: wait until the Summary the page reads has every card in its lane.
        await expect
          .poll(async () => {
            const response = await fetch(`${ownServe.url}api/projects/${id}/summary`);
            const served = ((await response.json()) as { tasks: { id: number; taskStatus: string }[] }).tasks;
            return cards.every(({ title, lane }) => served.find((task) => task.id === ids[title])?.taskStatus === lane);
          }, { message: 'the serve shows the seeded cards in their lanes' })
          .toBe(true);
        return ids;
      },
      async open(target, tab) {
        await target.goto(`/?project=${id}`);
        await expect(target.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
        if (tab) {
          await laneTab(target, new RegExp(`^${tab}`)).click();
          await expect(laneTab(target, new RegExp(`^${tab}`), true)).toBeVisible();
        }
        await laneInPlace(target);
      },
    });
  },
});

/** A lane tab of the phone screen; its name is the lane and its count, such as `Todo 2`. */
export const laneTab = (page: Page, name: string | RegExp, selected?: boolean): Locator =>
  page.getByRole('tab', { name, selected });

/** The lane on screen: the other two lanes are inert, so only this panel takes a finger or a screen reader. */
export const shownLane = (page: Page): Locator => page.locator('[role="tabpanel"]:not([inert])');

/**
 * Wait until the lane on screen has stopped sliding. A tab slides the lanes over a few frames, and a busy browser can
 * draw none of them for a while, so a card's box that holds still between two reads can still be where the card was
 * before the slide: a finger put there lands on another lane, and no hold chooses the card. This compares the lane's
 * place across frames the page has really drawn, so a page that draws nothing is never taken for one at rest.
 */
export async function laneInPlace(page: Page): Promise<void> {
  const lane = page.locator('.monitor-lanes [role="tabpanel"]:not([inert])');
  await expect
    .poll(
      () =>
        lane.evaluate(
          (element) =>
            new Promise<boolean>((resolve) => {
              const before = element.getBoundingClientRect().x;
              let frames = 3;
              const next = () => {
                frames -= 1;
                if (frames > 0) requestAnimationFrame(next);
                else resolve(element.getBoundingClientRect().x === before);
              };
              requestAnimationFrame(next);
            }),
        ),
      { message: 'the lane on screen has stopped sliding' },
    )
    .toBe(true);
}

/**
 * The element a finger lands on for a card: its swipe wrapper, which holds the card and the buttons a swipe shows.
 * The wrapper has no role or name, so it is found through the card's article.
 */
export const swipeCard = (page: Page, title: string | RegExp): Locator =>
  page.locator('[data-swipe-card]').filter({ has: page.getByRole('article', { name: title }) });

export interface Point {
  x: number;
  y: number;
}

/**
 * One finger: press at `from`, optionally run `afterPress` (a long press waits for the card to be chosen), move to
 * `to` in steps, and lift.
 */
export async function finger(page: Page, from: Point, to: Point, afterPress?: () => Promise<void>): Promise<void> {
  const cdp = await page.context().newCDPSession(page);
  try {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [from] });
    await afterPress?.();
    const steps = 12;
    for (let i = 1; i <= steps; i += 1) {
      await cdp.send('Input.dispatchTouchEvent', {
        type: 'touchMove',
        touchPoints: [{ x: from.x + ((to.x - from.x) * i) / steps, y: from.y + ((to.y - from.y) * i) / steps }],
      });
    }
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  } finally {
    await cdp.detach();
  }
}

/** Swipe sideways across an element (`direction` -1 is to the left) without holding it first. */
export async function swipeOver(page: Page, target: Locator, direction: -1 | 1): Promise<void> {
  const box = await settledBox(target);
  const y = box.y + box.height / 2;
  await finger(page, { x: box.x + box.width * (direction < 0 ? 0.8 : 0.2), y }, { x: box.x + box.width * (direction < 0 ? 0.2 : 0.8), y });
}

/** Hold a card until it is chosen, then slide it sideways without lifting. */
export async function holdAndSwipe(page: Page, card: Locator, direction: -1 | 1): Promise<void> {
  const box = await settledBox(card);
  const y = box.y + box.height / 2;
  await finger(
    page,
    { x: box.x + box.width * (direction < 0 ? 0.8 : 0.2), y },
    { x: box.x + box.width * (direction < 0 ? 0.2 : 0.8), y },
    () => expect(card).toHaveAttribute('data-armed', 'true'),
  );
}

/** A tile a swipe shows on a card: `Move #14 to Doing`, `Archive #14`. */
export const tile = (page: Page, name: RegExp): Locator => page.getByRole('button', { name });
