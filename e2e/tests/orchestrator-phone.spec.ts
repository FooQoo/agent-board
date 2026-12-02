import { spawn, type ChildProcess } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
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
import { openListButton, openMessageList } from '../helpers/answer';
import { expect, test } from '../helpers/fixtures';

// An iPhone-sized touch screen.
test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

const project = 'Orchestrate phone';
let home: string;
let serve: Serve | undefined;
let chat: ChildProcess | undefined;

/**
 * The stand-in chat: a process named `claude` that files the request with the real command, then
 * stays alive (a chat that is gone is ended by the board) and runs `orchestrate rm 1` each time
 * the test asks, writing the result to a file.
 */
const CHAT = `#!/bin/sh
AGBOARD="$1"
DIR="$2"
"$AGBOARD" --project "${project}" orchestrate request --no-wait --json > "$DIR/request.json"
while [ ! -f "$DIR/stop" ]; do
  if [ -f "$DIR/run" ]; then
    rm -f "$DIR/run"
    "$AGBOARD" --project "${project}" orchestrate rm 1 --json > "$DIR/out.json" 2> "$DIR/err.json"
    echo $? > "$DIR/exit.txt"
  fi
  sleep 0.2
done
`;

test.beforeAll(async () => {
  test.setTimeout(120_000);
  home = makeHome('orchestrator-phone');
  createEmptyProject(home, project);
  cliOk(project, ['add', 'A card', '--assignee', 'human', '--actor', 'human'], home);
  serve = await startServe(home);
});

test.afterAll(async () => {
  chat?.kill();
  if (serve) await stopServe(serve);
  if (home) removeHome(home);
});

/** The content of a file the chat writes, once it has any: the shell creates it before it fills it. */
const waitFor = async (file: string) => {
  await expect
    .poll(() => (existsSync(file) ? readFileSync(file, 'utf8').trim() : ''), { timeout: 20_000 })
    .not.toBe('');
  return readFileSync(file, 'utf8');
};

test('a chat is approved with one tap in its message on the phone, listed, revoked, and then refused', async ({ page }) => {
  const dir = join(home, 'chat');
  mkdirSync(dir, { recursive: true });
  const script = join(dir, 'claude');
  writeFileSync(script, CHAT);
  chmodSync(script, 0o755);
  const env = { ...process.env, AGBOARD_HOME: home, AGBOARD_AUTOSTART: '0', AGBOARD_OPEN_BROWSER: '0', AGBOARD_WATCH: 'poll', TZ: 'UTC' };
  delete env.AGBOARD_CONNECTION_SECRET;
  delete env.CLAUDE_CODE_SESSION_ID;
  chat = spawn('sh', [script, cliBinary(), dir], { cwd: home, env, stdio: 'ignore' });
  const request = JSON.parse((await waitFor(join(dir, 'request.json'))).split('\n')[0]) as { id: string; phrase: string };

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
  writeFileSync(join(dir, 'run'), '');
  await waitFor(join(dir, 'exit.txt'));
  expect(readFileSync(join(dir, 'err.json'), 'utf8')).toContain('not_connected');

  await approve.tap();
  await expect(sheet.getByRole('button', { name: /Approve this chat as an orchestrator/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(sheet).toHaveCount(0);

  // After it, the board decides by its own rule: only an archived card is deleted.
  writeFileSync(join(dir, 'exit.txt'), '');
  writeFileSync(join(dir, 'err.json'), '');
  writeFileSync(join(dir, 'run'), '');
  await expect.poll(() => readFileSync(join(dir, 'err.json'), 'utf8'), { timeout: 20_000 }).toContain('task_not_archived');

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
  writeFileSync(join(dir, 'err.json'), '');
  writeFileSync(join(dir, 'run'), '');
  await expect.poll(() => readFileSync(join(dir, 'err.json'), 'utf8'), { timeout: 20_000 }).toContain('not_connected');
  writeFileSync(join(dir, 'stop'), '');
});
