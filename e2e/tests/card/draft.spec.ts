import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test, type Page } from '../../helpers/fixtures';
import {
  cli,
  cliBinary,
  cliOk,
  listTasks,
  mainHome,
  mainProject,
  nextTaskId,
  resetBoard,
  taskBody,
  defaultAcceptanceBody,
  workspace,
  type CliResult,
  type TaskJson,
} from '../../helpers/cli';
import { waitForSync } from '../../helpers/ui';
import { putDraft } from '../../helpers/drafts';
import { readTaskRecord, writeTaskRecord } from '../../helpers/project-row';

// What a draft means for the CLI, and the limits of a body, with the real binary and a real serve.
// The CLI never makes a draft: only the page does, so each test uses the page for that one step.

interface ShownTask extends TaskJson {
  description: string;
  body: string;
  draft: 'human' | 'ai' | null;
  updatedAt: string;
  history: { at: string; reason: string }[];
}

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

function show(id: number): ShownTask {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

/** The whole board as the CLI reports it, without the time of the report. */
function board(): string {
  const { fetchedAt, ...rest } = JSON.parse(cliOk(mainProject, ['snapshot', '--json']).stdout);
  void fetchedAt;
  return JSON.stringify(rest);
}

async function open(page: Page, id: number): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
  await task(page, id).click();
}

/** Starts from a draft: there is no button for it, so the server is asked and the page reads the card again. */
async function startFromDraft(page: Page): Promise<void> {
  await putDraft(13);
  await open(page, 13);
  await expect(details(page).getByRole('region', { name: 'Draft' })).toBeVisible();
}

/** A body of exactly `count` characters as the CLI counts them: the text alone, with no surrounding template. */
function bodyOfLength(count: number): string {
  return taskBody('あ'.repeat(count));
}

/** A folder of this one test's own, removed when the test ends. */
const withWork = test.extend<{ work: string }>({
  work: async ({}, use) => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-draft-'));
    await use(dir);
    rmSync(dir, { recursive: true, force: true });
  },
});

test.beforeEach(() => {
  resetBoard(mainProject);
});

test('a draft is read-only for edit, mv, and state, and everything else still works; finalizing lifts it', async ({
  page,
}) => {
  // Card #13 is an idle Doing card of the AI, so all three writes are valid for it when it is not a draft.
  await open(page, 13);
  await startFromDraft(page);
  await expect.poll(() => show(13).draft).toBe('human');

  const before = board();
  const refused: [string, string[]][] = [
    ['edit', ['edit', '13', '--title', 'Changed by an agent']],
    ['mv', ['mv', '13', 'done', '--actor', 'ai', '--reason', 'Finished.']],
    ['state', ['state', '13', 'running', '--actor', 'ai', '--reason', 'Resuming.']],
  ];
  for (const [name, args] of refused) {
    const result: CliResult = cli(mainProject, args);
    expect(result.code, name).toBe(1);
    expect(result.stdout, name).toBe('');
    // The message is English and says what to do.
    expect(result.stderr, name).toContain('task #13 is a draft and read-only for agents.');
    expect(result.stderr, name).toContain('Wait for the user to finalize it, then try again.');
    const json = cli(mainProject, [...args, '--json']);
    expect(json.code, name).toBe(1);
    expect(JSON.parse(json.stderr || json.stdout).error.code, name).toBe('task_is_draft');
  }
  // Nothing changed, not even the time or the history.
  expect(board()).toBe(before);

  // Reading, listing, and adding keep working, and the draft is visible in each.
  expect(show(13)).toMatchObject({ id: 13, draft: 'human' });
  expect(cliOk(mainProject, ['show', '13']).stdout).toContain('Draft: human');
  expect(cliOk(mainProject, ['ls']).stdout).toMatch(/#13 Check the board display \[AI\] \[draft\]/);
  expect(cliOk(mainProject, ['ls']).stdout).not.toMatch(/#14 .*\[draft\]/);
  expect(JSON.parse(cliOk(mainProject, ['ls', '--json']).stdout).tasks.find((c: ShownTask) => c.id === 13).draft).toBe('human');
  expect(JSON.parse(cliOk(mainProject, ['snapshot', '--json']).stdout).tasks.find((c: ShownTask) => c.id === 13).draft).toBe('human');
  const added = JSON.parse(cliOk(mainProject, ['add', 'Made while a draft exists', '--json']).stdout).task;
  expect(added).toMatchObject({ draft: null, taskStatus: 'todo', agentStatus: 'idle' });

  // The page and the CLI agree; a person can finalize and the agent can write again.
  await details(page).getByRole('button', { name: 'Finalize' }).click();
  await expect(details(page).getByRole('region', { name: 'Draft' })).toHaveCount(0);
  expect(show(13).draft).toBeNull();
  expect(cliOk(mainProject, ['edit', '13', '--title', 'Changed by an agent']).code).toBe(0);
  cliOk(mainProject, ['state', '13', 'running', '--actor', 'ai', '--reason', 'Resuming.']);
  // Card #13 has an open condition, which only a person's move may pass over.
  cliOk(mainProject, ['mv', '13', 'done', '--actor', 'human', '--reason', 'Finished.']);
  expect(show(13)).toMatchObject({ title: 'Changed by an agent', taskStatus: 'done' });
});

test('a plan in the Backlog takes AI edits and history but not a move to Doing or state; the AI sends it to Todo when told, and a person can too', async () => {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, [
    'add',
    'Proposed by the AI',
    `--desc=${defaultAcceptanceBody}`,
    '--assignee',
    'ai',
    '--actor',
    'ai',
    '--backlog',
  ]);
  expect(show(id)).toMatchObject({ draft: null, taskStatus: 'backlog' });
  expect(cliOk(mainProject, ['ls']).stdout).toMatch(
    new RegExp(`Backlog\\n\\s+#${id} Proposed by the AI \\[AI\\]`),
  );

  // The AI can keep shaping its own plan.
  cliOk(mainProject, ['edit', String(id), '--title', 'Proposed again']);
  cliOk(mainProject, ['history', 'add', String(id), '--reason', 'Refined the plan.']);
  expect(show(id)).toMatchObject({ title: 'Proposed again', taskStatus: 'backlog' });

  // It cannot start or run it from the Backlog, and nothing changes.
  const before = board();
  for (const [args, code] of [
    [['mv', String(id), 'doing', '--actor', 'ai', '--reason', 'Go.'], 'task_in_backlog'],
    [['state', String(id), 'running', '--actor', 'ai', '--reason', 'Go.'], 'task_in_backlog'],
  ] as const) {
    const refused = cli(mainProject, [...args, '--json']);
    expect(refused.code, args[0]).toBe(1);
    expect(JSON.parse(refused.stderr || refused.stdout).error.code, args[0]).toBe(code);
  }
  expect(board()).toBe(before);

  // When the user tells it to start, the AI sends it to Todo, and then works on it.
  cliOk(mainProject, ['mv', String(id), 'todo', '--actor', 'ai', '--reason', 'The user said to start it.']);
  expect(show(id).taskStatus).toBe('todo');
  expect(show(id).history.at(-1)?.reason).toContain('The user said to start it.');
  cliOk(mainProject, ['mv', String(id), 'doing', '--actor', 'ai', '--reason', 'Go.']);
  expect(show(id).taskStatus).toBe('doing');

  // A person can send a Backlog card to Todo too.
  const other = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Proposed later', `--desc=${defaultAcceptanceBody}`, '--assignee', 'ai', '--actor', 'ai', '--backlog']);
  cliOk(mainProject, ['mv', String(other), 'todo', '--actor', 'human']);
  expect(show(other).taskStatus).toBe('todo');
});

withWork('a body of exactly 50,000 characters is accepted for add, edit, and --desc -, and one more is refused with nothing stored', async ({ work }) => {
  const exact = bodyOfLength(50_000);
  const over = bodyOfLength(50_001);
  const exactFile = path.join(work, 'exact.md');
  const overFile = path.join(work, 'over.md');
  writeFileSync(exactFile, exact);
  writeFileSync(overFile, over);

  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Exact limit', '--desc-file', exactFile, '--assignee', 'human']);
  expect([...show(id).body].length).toBe(50_000);
  const stdin = spawnSync(cliBinary(), ['--project', mainProject, 'add', 'From stdin', '--desc', '-', '--assignee', 'human', '--actor', 'human'], {
    env: { ...process.env, AGBOARD_HOME: mainHome(), TZ: 'UTC' },
    input: exact,
    encoding: 'utf8',
  });
  expect(stdin.status).toBe(0);
  expect(show(id + 1).body).toBe(exact);

  // One more is refused with the count and the limit, and nothing is stored.
  const before = board();
  for (const args of [
    ['add', 'Too long', '--desc-file', overFile, '--assignee', 'human'],
    ['edit', String(id), '--desc-file', overFile],
  ]) {
    const result = cli(mainProject, args);
    expect(result.code, args.join(' ')).toBe(2);
    expect(result.stderr).toContain('Descriptions must be 50,000 characters or fewer. This one has 50001.');
  }
  expect(board()).toBe(before);

  // CRLF is stored as LF.
  const crlfFile = path.join(work, 'crlf.md');
  writeFileSync(crlfFile, taskBody('line one\nline two').replace(/\n/g, '\r\n'));
  cliOk(mainProject, ['edit', String(id), '--desc-file', crlfFile]);
  expect(show(id).description).not.toContain('\r');
  expect(show(id).description).toContain('line one\nline two');
});

withWork('a backup is a copy of the project folder; copying it back brings a draft back exactly as it left', async ({ page, work }) => {
  // The fixture has no drafts; every card comes back a non-draft.
  expect(listTasks(mainProject).length).toBe(8);
  for (const item of listTasks(mainProject)) expect(show(item.id).draft, `#${item.id}`).toBeNull();

  await open(page, 13);
  await startFromDraft(page);
  await expect.poll(() => show(13).draft).toBe('human');

  // The backup copies the card and epic files of the project and the task states the database holds
  // (MODEL.md, backups).
  const folder = workspace(mainProject).folder;
  const backup = path.join(work, 'folder-backup');
  for (const part of ['tasks', 'epics']) {
    if (existsSync(path.join(folder, part))) cpSync(path.join(folder, part), path.join(backup, part), { recursive: true });
  }
  const states = listTasks(mainProject).map((item) => ({ id: item.id, doc: readTaskRecord(folder, item.id) }));
  expect(states.find((state) => state.id === 13)?.doc).toContain('"draft": "human"');

  // Back to the seeded board, then the backup: the draft returns exactly as it left.
  resetBoard(mainProject);
  expect(show(13).draft).toBeNull();
  for (const part of ['tasks', 'epics']) {
    rmSync(path.join(folder, part), { recursive: true, force: true });
    if (existsSync(path.join(backup, part))) cpSync(path.join(backup, part), path.join(folder, part), { recursive: true });
  }
  for (const state of states) if (state.doc !== null) writeTaskRecord(folder, state.id, state.doc);
  expect(show(13).draft).toBe('human');
  for (const item of listTasks(mainProject)) {
    if (item.id !== 13) expect(show(item.id).draft, `#${item.id}`).toBeNull();
  }
});
