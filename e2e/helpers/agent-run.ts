import { mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { installFakeAgents, type FakeAgents } from './agents/install.mjs';
import {
  cliBinary,
  cliOk,
  connectFixtureAgent,
  createEmptyProject,
  makeHome,
  projectId,
  removeHome,
  serveStartTimeout,
  startServe,
  stopServe,
  workspace,
} from './cli';
import { readProjectDocument, writeProjectDocument } from './project-row';
import { expect, test as base } from './fixtures';

// A board whose agent is the shared fake `claude` (docs/dev/concepts/fake-agents.md), for the specs that start runs
// and read their logs. Each worker has one serve on a data area of its own. Every test gets a project of its own (one
// session runs in a project's workspace at a time, so a run left live would block the next test), whose agent has the
// tool `claude-code`; `Run queue` is made once, with an agent that may run one session, for the test of a run that
// waits. A test adds the cards it needs and chooses the script of its runs with `fake.useScript`. The main serve of
// the suite has no tool for its agent, so it cannot start a run.

export const QUEUE_PROJECT = 'Run queue';

export interface RunBoard {
  home: string;
  /** The project of this test: a board of its own, so no run of another test holds its workspace. */
  project: string;
  /** The address of this worker's serve of the run board. */
  url: string;
  fake: FakeAgents;
  /** The `agboard` command of `project`, as a person at a terminal runs it; returns what it printed. */
  cli: (project: string, ...args: string[]) => string;
  /** The address of the board of `project`. */
  boardUrl: (project?: string) => string;
  /** Adds an AI card in Todo with `title` and returns its number. */
  addCard: (title: string, project?: string) => number;
}

/** Registers the project's first agent, gives it the fake `claude` as its tool, and sets how many sessions it may run. */
function prepareProject(home: string, project: string, maxSessions: number): void {
  createEmptyProject(home, project);
  cliOk(project, ['add', 'Seed', '--assignee', 'ai', '--actor', 'human'], home);
  connectFixtureAgent(home, project);
  const file = workspace(project, home).folder;
  const registry = JSON.parse(readProjectDocument(file, 'agents') ?? '{}');
  for (const agent of registry.agents) {
    agent.tool = 'claude-code';
    agent.maxSessions = maxSessions;
  }
  writeProjectDocument(file, 'agents', JSON.stringify(registry));
}

let nextProject = 0;

export const test = base.extend<{ runBoard: RunBoard }, { runServe: RunBoard }>({
  runServe: [
    async ({}, use, workerInfo) => {
      const home = makeHome(`run-${workerInfo.workerIndex}`);
      const fakeDir = mkdtempSync(path.join(os.tmpdir(), `agent-board-e2e-run-${workerInfo.workerIndex}-`));
      const fake = installFakeAgents(fakeDir, { binary: cliBinary() });
      prepareProject(home, QUEUE_PROJECT, 1);
      const serve = await startServe(home, 0, { env: fake.env });
      const cli = (project: string, ...args: string[]) => cliOk(project, args, home).stdout;
      await use({
        home,
        url: serve.url,
        fake,
        cli,
        project: QUEUE_PROJECT,
        boardUrl: (project = QUEUE_PROJECT) => new URL(`/?project=${projectId(project, home)}`, serve.url).href,
        addCard: (title, project = QUEUE_PROJECT) =>
          (JSON.parse(cli(project, 'add', title, '--assignee', 'ai', '--actor', 'human', '--json')) as { task: { id: number } }).task.id,
      });
      await stopServe(serve);
      removeHome(home);
      rmSync(fakeDir, { recursive: true, force: true });
    },
    { scope: 'worker', timeout: serveStartTimeout + 60_000 },
  ],
  // Every test starts with the default script and no signals or marks.
  runBoard: [
    async ({ runServe }, use, testInfo) => {
      runServe.fake.reset();
      // One session of the agent runs in a project's workspace at a time, and a run a test leaves live would hold it
      // for the next test of the worker, so every test works in a project of its own.
      const project = `Run ${testInfo.workerIndex}-${nextProject++}`;
      prepareProject(runServe.home, project, 20);
      await expect
        .poll(async () => {
          const listed = (await (await fetch(`${runServe.url}api/projects`)).json()) as { projects: { id: string }[] };
          return listed.projects.some((candidate) => candidate.id === projectId(project, runServe.home));
        })
        .toBe(true);
      const cli = (name: string, ...args: string[]) => cliOk(name, args, runServe.home).stdout;
      await use({
        ...runServe,
        project,
        boardUrl: (name = project) => new URL(`/?project=${projectId(name, runServe.home)}`, runServe.url).href,
        addCard: (title, name = project) =>
          (JSON.parse(cli(name, 'add', title, '--assignee', 'ai', '--actor', 'human', '--json')) as { task: { id: number } }).task.id,
      });
    },
    { auto: true },
  ],
  baseURL: async ({ runServe }, use) => {
    await use(runServe.url);
  },
});

export { expect };

/** The note field of an open run log. */
export const noteField = (dialog: Locator): Locator => dialog.getByRole('textbox', { name: 'Note to the run' });

/** The Send button of a run log's composer. */
export const sendButton = (dialog: Locator): Locator => dialog.getByRole('button', { name: 'Send', exact: true });

/** The run log dialog that is open. */
export const runLog = (page: Page): Locator => page.getByRole('dialog', { name: /Run log/ });

const isPhone = (page: Page): boolean => (page.viewportSize()?.width ?? 1280) < 768;

/** Opens the card `title` in the lane `lane` of the board that is shown; on a phone the lanes are tabs. */
export async function openCard(page: Page, title: string | RegExp, lane: 'Todo' | 'Doing' | 'Done' = 'Todo'): Promise<void> {
  if (isPhone(page)) await page.getByRole('tab', { name: new RegExp(`^${lane}`) }).click();
  await page.getByRole('button', { name: title }).first().click();
}

/**
 * Starts a card that never ran with Run now in its details, which opens its execution log, and returns the log.
 * By default it waits until the log takes notes (the run is live) and shows the first line of the script `chat-plain`.
 * A script that ends its turn at once has no field to wait for (`live: false`), and a long log follows its end, so
 * the greeting is far above the rows that are drawn (`greeting: false`).
 */
export async function runNow(
  page: Page,
  board: RunBoard,
  title: string,
  options: { greeting?: boolean; live?: boolean; project?: string } = {},
): Promise<Locator> {
  const { greeting = true, live = true, project } = options;
  await page.goto(board.boardUrl(project));
  await openCard(page, new RegExp(title));
  await page.getByRole('button', { name: 'Run now' }).click();
  const dialog = runLog(page);
  await expect(dialog).toBeVisible();
  // The composer takes notes and pictures only once the run is read too; until then a picture
  // given to its picker is dropped.
  if (live) await expect(noteField(dialog)).toBeEditable();
  if (greeting) await expect(dialog.getByText('Ready for instructions.')).toBeVisible();
  return dialog;
}
