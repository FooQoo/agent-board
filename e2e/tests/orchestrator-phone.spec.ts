import { spawn, type ChildProcess } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import { join } from 'node:path';
import {
  cliBinary,
  cliOk,
  createEmptyProject,
  makeHome,
  projectId,
  removeHome,
  startServe,
  stopServe,
  type Serve,
} from '../helpers/cli';
import { installFakeAgents, type FakeAgents } from '../helpers/agents/install.mjs';
import { openListButton, openMessageList } from '../helpers/answer';
import { expect, test } from '../helpers/fixtures';

// An iPhone-sized touch screen.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

const project = 'Orchestrate phone';
let home: string;
let serve: Serve | undefined;
let chat: ChildProcess | undefined;

/**
 * The stand-in chat is the shared fake `claude` started as a chat (script `orchestrator-chat`): a process named
 * `claude` that files the request with the real command, then stays alive (a chat that is gone is ended by the
 * board) and runs `orchestrate rm 1` each time the test sends the next signal, keeping each result.
 */
let fakeDir: string;
let fake: FakeAgents;

test.beforeAll(async () => {
  test.setTimeout(120_000);
  home = makeHome('orchestrator-phone');
  createEmptyProject(home, project);
  cliOk(project, ['add', 'A card', '--assignee', 'human', '--actor', 'human'], home);
  fakeDir = mkdtempSync(join(os.tmpdir(), 'agent-board-e2e-fake-orchestrator-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  fake.useScript('orchestrator-chat');
  serve = await startServe(home, 0, { env: fake.env });
});

test.afterAll(async () => {
  chat?.kill();
  if (serve) await stopServe(serve);
  if (home) removeHome(home);
  if (fakeDir) rmSync(fakeDir, { recursive: true, force: true });
});

/** What the chat's command printed, once it ran: the chat keeps each result as a whole file, so there is no partial read. */
const outputOf = async (name: string) => {
  await expect.poll(() => fake.output(name) !== undefined, { timeout: 20_000 }).toBe(true);
  const { stdout, stderr } = fake.output(name)!;
  return { stdout, stderr };
};

test('a chat is approved with one tap in its message on the phone, listed, revoked, and then refused', async ({ page }) => {
  const env: NodeJS.ProcessEnv = { ...process.env, AGBOARD_HOME: home, AGBOARD_AUTOSTART: '0', AGBOARD_OPEN_BROWSER: '0', AGBOARD_WATCH: 'poll', TZ: 'UTC' };
  delete env.AGBOARD_CONNECTION_SECRET;
  delete env.CLAUDE_CODE_SESSION_ID;
  chat = spawn(join(fake.bin, 'claude'), ['chat', '--var', `project=${project}`], { cwd: home, env, stdio: 'ignore' });
  const request = JSON.parse((await outputOf('request')).stdout.split('\n')[0]) as { id: string; phrase: string };

  // The request is an ordinary message with what the chat is and where it runs.
  await page.goto(new URL(`/?project=${projectId(project, home)}`, serve!.url).href);
  await expect(openListButton(page)).toBeVisible({ timeout: 20_000 });
  const sheet = await openMessageList(page);
  await sheet.getByRole('button', { name: /Approve this chat as an orchestrator/ }).click();
  await expect(sheet.getByText(request.phrase)).toBeVisible();
  await expect(sheet.getByText(home)).toBeVisible();
  const approve = sheet.getByRole('button', { name: 'Approve', exact: true });
  const deny = sheet.getByRole('button', { name: 'Deny', exact: true });
  const [a, d] = [await approve.boundingBox(), await deny.boundingBox()];
  expect(Math.abs(a!.width - d!.width)).toBeLessThanOrEqual(2);
  expect(Math.abs(a!.height - d!.height)).toBeLessThanOrEqual(2);
  expect(a!.height).toBeGreaterThanOrEqual(44);

  // Before the tap the chat can do nothing.
  fake.signal('run-1');
  expect((await outputOf('rm-1')).stderr).toContain('not_connected');

  await approve.tap();
  await expect(sheet.getByRole('button', { name: /Approve this chat as an orchestrator/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);

  // After it, the board decides by its own rule: only an archived card is deleted.
  fake.signal('run-2');
  expect((await outputOf('rm-2')).stderr).toContain('task_not_archived');

  // Only that a chat is connected is shown, and Revoke ends the connection at once.
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('region', { name: 'Agents', exact: true }).getByRole('button', { name: 'Manage' }).click();
  const agents = page.getByRole('dialog', { name: 'Agents', exact: true });
  const list = agents.getByRole('region', { name: 'Orchestrators' });
  await expect(list.getByText('Connected', { exact: true })).toBeVisible();
  await list.getByRole('button', { name: 'Revoke' }).tap();
  await expect(list.getByText('Not connected', { exact: true })).toBeVisible();
  await expect(list.getByRole('button', { name: 'Revoke' })).toHaveCount(0);

  // The next write is refused.
  fake.signal('run-3');
  expect((await outputOf('rm-3')).stderr).toContain('not_connected');
  fake.signal('stop');
});
