import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { expect, test } from '../helpers/fixtures';
import {
  rapOk,
  connectFixtureAgent,
  createEmptyProject,
  defaultAcceptanceBody,
  makeHome,
  projectId,
  removeHome,
  workspace,
} from '../helpers/rap';
import { startPhoneEntrance, type PhoneEntrance } from '../helpers/monitor';

// Moving a card never starts anything by itself. When a person moves one runnable card to Todo or Doing, the board
// asks whether to start the assigned agent; Yes is the Run now start, No or closing is just the move.
test.describe.configure({ mode: 'serial' });

const WITH_TOOL = 'Start question';
const NO_TOOL = 'No tool';
const QUESTION = 'Start the assigned agent now?';
let home: string;
let entrance: PhoneEntrance | undefined;

const cli = (project: string, ...args: string[]) => rapOk(project, args, home);
const laneOf = (project: string, id: number) =>
  (JSON.parse(cli(project, 'show', String(id), '--json').stdout) as { task: { taskStatus: string } }).task.taskStatus;

function addTask(project: string, title: string, ...flags: string[]): number {
  const added = JSON.parse(cli(project, 'add', title, '--assignee', 'ai', '--actor', 'ai', '--json', `--desc=${defaultAcceptanceBody}`, ...flags).stdout);
  return added.task.id as number;
}

/** Gives the project's agents a tool, as the Agents settings do. */
function giveTool(project: string) {
  const file = path.join(workspace(project, home).folder, 'agents.json');
  const agents = JSON.parse(readFileSync(file, 'utf8'));
  for (const agent of agents.agents) agent.tool = 'codex';
  writeFileSync(file, JSON.stringify(agents));
}

/** The state of the card's run as the board reads it. */
async function runState(project: string, id: number): Promise<string> {
  const response = await fetch(new URL(`/api/projects/${projectId(project, home)}/tasks/${id}/run`, entrance!.pcOrigin));
  return ((await response.json()) as { state: string }).state;
}

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('start-after-move');
  createEmptyProject(home, WITH_TOOL);
  createEmptyProject(home, NO_TOOL);
  for (const project of [WITH_TOOL, NO_TOOL]) {
    // The fixture connection needs an AI task to attach to.
    cli(project, 'add', 'Seed', '--assignee', 'ai', '--actor', 'human');
    connectFixtureAgent(home, project);
  }
  giveTool(WITH_TOOL);
  entrance = await startPhoneEntrance(home);
});

test.afterAll(async () => {
  await entrance?.stop();
  if (home) removeHome(home);
});

const boardUrl = (project: string) => new URL(`/?project=${projectId(project, home)}`, entrance!.pcOrigin).href;

async function settledBox(locator: Locator) {
  await expect(locator).toBeVisible();
  let last = '';
  await expect
    .poll(async () => {
      const now = JSON.stringify(await locator.boundingBox());
      const still = now === last;
      last = now;
      return still;
    })
    .toBe(true);
  const box = await locator.boundingBox();
  if (!box) throw new Error('The lanes are not laid out.');
  return box;
}

async function dragTodoToDoing(page: Page, name: RegExp) {
  const source = await settledBox(page.getByRole('region', { name: 'Todo' }).getByRole('button', { name }));
  const target = await settledBox(page.getByRole('region', { name: 'Doing' }));
  await page.mouse.move(source.x + source.width / 2, source.y + source.height / 2);
  await page.mouse.down();
  await page.mouse.move(source.x + source.width / 2 + 20, source.y + source.height / 2 + 20, { steps: 5 });
  await page.mouse.move(target.x + target.width / 2, target.y + 200, { steps: 15 });
  await page.mouse.up();
}

async function sendFromDetails(page: Page, title: RegExp) {
  await page.getByRole('region', { name: 'Backlog' }).getByRole('button', { name: title }).click();
  await page.getByRole('complementary').filter({ hasText: 'Backlog' }).getByRole('button', { name: 'Send to Todo' }).click();
}

test('PC: nothing is asked for an agent move; No and closing only move the card; Yes starts it like Run now', async ({ page }) => {
  const no = addTask(WITH_TOOL, 'Answer No', '--backlog');
  const close = addTask(WITH_TOOL, 'Close it', '--backlog');
  const yes = addTask(WITH_TOOL, 'Answer Yes', '--backlog');
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(boardUrl(WITH_TOOL));

  // A move by an agent asks nothing, even for a card that could run (before any Run now replaces the connection).
  const byAgent = addTask(WITH_TOOL, 'Moved by an agent');
  cli(WITH_TOOL, 'mv', String(byAgent), 'doing', '--actor', 'ai');
  await expect(page.getByRole('region', { name: 'Doing' }).getByRole('button', { name: /Moved by an agent/ })).toBeVisible();
  await page.waitForTimeout(500);
  await expect(page.getByRole('dialog', { name: QUESTION })).toHaveCount(0);

  await sendFromDetails(page, /Answer No/);
  const dialog = page.getByRole('dialog', { name: QUESTION });
  await expect(dialog).toContainText('Answer No');
  const [noBox, yesBox] = await Promise.all([
    dialog.getByRole('button', { name: 'No' }).boundingBox(),
    dialog.getByRole('button', { name: 'Yes' }).boundingBox(),
  ]);
  expect(Math.abs((noBox?.width ?? 0) - (yesBox?.width ?? 1))).toBeLessThan(2);
  expect(Math.abs((noBox?.height ?? 0) - (yesBox?.height ?? 1))).toBeLessThan(2);
  await dialog.getByRole('button', { name: 'No' }).click();
  await expect(dialog).toHaveCount(0);
  await expect.poll(() => laneOf(WITH_TOOL, no)).toBe('todo');
  expect(await runState(WITH_TOOL, no)).toBe('none');

  await sendFromDetails(page, /Close it/);
  await expect(page.getByRole('dialog', { name: QUESTION })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: QUESTION })).toHaveCount(0);
  await expect.poll(() => laneOf(WITH_TOOL, close)).toBe('todo');
  expect(await runState(WITH_TOOL, close)).toBe('none');

  await sendFromDetails(page, /Answer Yes/);
  await page.getByRole('dialog', { name: QUESTION }).getByRole('button', { name: 'Yes' }).click();
  await expect(page.getByRole('dialog', { name: QUESTION })).toHaveCount(0);
  // Run now starts the agent from the board, so the card is in Doing and running (not Todo).
  await expect.poll(() => laneOf(WITH_TOOL, yes)).toBe('doing');
  await expect.poll(() => runState(WITH_TOOL, yes)).toMatch(/queued|running/);
});

test('PC: a drag to Doing asks, and Yes sends the Run now request', async ({ page }) => {
  const id = addTask(WITH_TOOL, 'Drag me');
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(boardUrl(WITH_TOOL));
  await dragTodoToDoing(page, /Drag me/);
  const dialog = page.getByRole('dialog', { name: QUESTION });
  await expect(dialog).toBeVisible();
  const started = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith(`/tasks/${id}/run`));
  await dialog.getByRole('button', { name: 'Yes' }).click();
  await started;
  await expect.poll(() => laneOf(WITH_TOOL, id)).toBe('doing');
  await expect(dialog).toHaveCount(0);
});

test('PC: nothing is asked for an agent without a tool, or a card you own', async ({ page }) => {
  const noTool = addTask(NO_TOOL, 'Plan without tool', '--backlog');
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.goto(boardUrl(NO_TOOL));
  await sendFromDetails(page, /Plan without tool/);
  await expect.poll(() => laneOf(NO_TOOL, noTool)).toBe('todo');
  await page.waitForTimeout(500);
  await expect(page.getByRole('dialog', { name: QUESTION })).toHaveCount(0);

  const own = JSON.parse(cli(WITH_TOOL, 'add', 'Mine', '--assignee', 'human', '--actor', 'human', '--json').stdout).task.id;
  await page.goto(boardUrl(WITH_TOOL));
  await dragTodoToDoing(page, /Mine/);
  await expect.poll(() => laneOf(WITH_TOOL, own)).toBe('doing');
});

test.describe('phone', () => {
  test.use({ hasTouch: true });

  test('phone: the send of one picked card asks with a bottom sheet, and No keeps it in Todo', async ({ page }) => {
    const no = addTask(WITH_TOOL, 'Phone No', '--backlog');
    const yes = addTask(WITH_TOOL, 'Phone Yes', '--backlog');
    await entrance!.open(page, `${entrance!.phoneOrigin}/?project=${projectId(WITH_TOOL, home)}`);
    await expect(page.getByRole('tablist', { name: 'Lanes' })).toBeVisible();
    const send = async (id: number) => {
      await page.getByRole('tab', { name: /^Backlog/ }).click();
      await page.getByRole('button', { name: 'Select cards' }).click();
      await page.getByRole('checkbox', { name: `Select #${id}` }).click();
      await page.getByRole('region', { name: 'Send selected cards' }).getByRole('button', { name: 'Send to Todo (1)' }).click();
    };
    await send(no);
    const sheet = page.getByRole('dialog', { name: QUESTION });
    await expect(sheet).toBeVisible();
    for (const name of ['Yes', 'No']) {
      const box = await sheet.getByRole('button', { name }).boundingBox();
      expect(box?.height ?? 0).toBeGreaterThanOrEqual(44);
    }
    await sheet.getByRole('button', { name: 'No' }).click();
    await expect(sheet).toHaveCount(0);
    await expect.poll(() => laneOf(WITH_TOOL, no)).toBe('todo');
    expect(await runState(WITH_TOOL, no)).toBe('none');

    await send(yes);
    const started = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith(`/tasks/${yes}/run`));
    await page.getByRole('dialog', { name: QUESTION }).getByRole('button', { name: 'Yes' }).click();
    await started;
    await expect(page.getByRole('dialog', { name: QUESTION })).toHaveCount(0);
  });
});
