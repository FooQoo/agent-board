import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { expect, test } from '../helpers/fixtures';
import {
  cliBinary,
  cliEnv,
  connectFixtureAgent,
  defaultAcceptanceBody,
  cliCatalogOk,
  cliOk,
  makeHome,
  removeHome,
  replaceFileAtomically,
  startServe,
  stopServe,
  workspace,
} from '../helpers/cli';
import { readBoardAfterReset } from '../helpers/ui';
import { fillAnswer, send, openAnswer } from '../helpers/answer';
import { closeMessages } from '../helpers/answer-flow';

function run(args: string[], home: string, cwd: string, input = ''): { code: number; stdout: string; stderr: string } {
  const result = spawnSync(cliBinary(), args, {
    cwd,
    env: cliEnv(home, 'Workflow E2E'),
    encoding: 'utf8',
    input,
  });
  if (result.error) throw result.error;
  return { code: result.status ?? -1, stdout: result.stdout, stderr: result.stderr };
}

function startWaiter(home: string, cwd: string, project: string, id: number): ChildProcess {
  const child = spawn(cliBinary(), [
    '--project', project,
    'message', 'ask', '--actor', 'ai', '--task', String(id),
    '--questions-json', JSON.stringify({
      questions: [{
        body: 'Which release plan should we use?',
        choices: [{ id: 'a', label: 'Plan A' }, { id: 'b', label: 'Plan B' }],
      }],
    }),
  ], {
    cwd,
    env: cliEnv(home, project),
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return child;
}

function waiterResult(child: ChildProcess): Promise<{ code: number | null; stdout: string; stderr: string }> {
  return new Promise((resolve, reject) => {
    let stdout = '';
    let stderr = '';
    child.stdout?.setEncoding('utf8').on('data', (chunk: string) => { stdout += chunk; });
    child.stderr?.setEncoding('utf8').on('data', (chunk: string) => { stderr += chunk; });
    child.once('error', reject);
    child.once('close', (code) => resolve({ code, stdout, stderr }));
  });
}

test('project setup, progress hook, indefinite question, auto-Done, and AI write guard work together', async ({ page }, testInfo) => {
  const home = makeHome('progress-workflow');
  const projectFolder = path.join(home, 'project-root');
  const nested = path.join(projectFolder, 'nested');
  const work = path.join(nested, 'work');
  mkdirSync(work, { recursive: true });
  let serve: Awaited<ReturnType<typeof startServe>> | undefined;
  let waiter: ChildProcess | undefined;
  try {
    cliCatalogOk(['project', 'create', 'Workflow E2E', '--folder', projectFolder], home);
    cliCatalogOk(['project', 'bind', 'Workflow E2E', '--folder', nested], home);
    const project = 'Workflow E2E';
    const projectId = JSON.parse(cliCatalogOk(['project', 'ls', '--json'], home).stdout)
      .projects.find((item: { name: string }) => item.name === 'Workflow E2E').id as string;

    const projectArgs = (args: string[]) => ['--project', project, ...args];
    cliOk(project, ['epic', 'add', 'RELEASE', '--name', 'Release work', '--actor', 'human'], home);
    cliOk(project, ['add', 'Publish release', '--epic', 'RELEASE', '--assignee', 'ai', '--actor', 'human', `--desc=---\nacceptance:\n  - id: AC-1\n    text: Release plan confirmed\n    done: false\n---\nPrivate task body for progress omission check.`], home);
    cliOk(project, ['add', 'Prepare release notes', '--epic', 'RELEASE', '--assignee', 'ai', '--actor', 'human', `--desc=${defaultAcceptanceBody}Another private task body.`], home);
    connectFixtureAgent(home, project);
    const tasks = JSON.parse(cliOk(project, ['ls', '--json'], home).stdout).tasks as Array<{ id: number; title: string }>;
    const publish = tasks.find((task) => task.title === 'Publish release')!.id;
    const notes = tasks.find((task) => task.title === 'Prepare release notes')!.id;
    cliOk(project, ['epic', 'edit', 'RELEASE', '--waves', `${notes}`, `${publish}`], home);

    const progress = run(['progress', '--json'], home, work);
    expect(progress.code, progress.stderr).toBe(0);
    const progressJson = JSON.parse(progress.stdout);
    expect(progressJson.epics[0].tasks.map((task: { id: number }) => task.id)).toEqual([notes, publish]);
    expect(JSON.stringify(progressJson)).not.toContain('Private task body');

    const hook = run(['hook', '--agent', 'codex', '--json'], home, work, JSON.stringify({
      hook_event_name: 'SessionStart',
      cwd: work,
    }));
    expect(hook.code, hook.stderr).toBe(0);
    const hookOutput = JSON.parse(hook.stdout).hookSpecificOutput.additionalContext as string;
    expect(hookOutput).toContain('AGBOARD_PROGRESS\n');
    expect(hookOutput).toContain('Workflow E2E');
    const unregistered = run(['progress', '--json'], home, home);
    expect(unregistered.code).not.toBe(0);
    expect(unregistered.stderr).toContain('folder_unbound');

    const taskFile = path.join(workspace(project, home).folder, 'tasks', String(publish), 'TASK.md');
    const taskBeforeAcceptance = readFileSync(taskFile, 'utf8');
    const taskWithAcceptance = taskBeforeAcceptance
      .replace('Private task body for progress omission check.', 'Publish the approved release.')
      // A final result is held while a condition is open, so the condition is done before it is recorded.
      .replace('done: false', 'done: true');
    replaceFileAtomically(taskFile, taskWithAcceptance);
    cliOk(project, ['mv', String(publish), 'doing', '--actor', 'ai', '--reason', 'Preparing release'], home);
    serve = await startServe(home);
    waiter = startWaiter(home, work, project, publish);
    const waitResult = waiterResult(waiter);
    await expect.poll(async () => {
      if (waiter!.exitCode !== null) {
        const result = await waitResult;
        throw new Error(`wait command exited ${result.code}: ${result.stderr}${result.stdout}`);
      }
      return JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task.awaitingAnswer;
    }).toBe(true);

    // A card with every condition done is not moved to Done while it waits for a human answer.
    expect((await page.request.post(new URL('/api/notify', serve.url).toString())).status()).toBe(204);
    expect(JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task.acceptance)
      .toEqual([{ id: 'AC-1', text: 'Release plan confirmed', done: true }]);
    expect(JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task)
      .toMatchObject({ taskStatus: 'doing', awaitingAnswer: true });

    await page.goto(`${serve.url}?project=${projectId}`);
    // The file was edited behind the server's back: read the board again before the card is opened.
    await readBoardAfterReset(page, { origin: serve.url.replace(/\/$/, ''), project, home });
    const taskButton = page.getByRole('button', { name: new RegExp(`^#${publish}(?!\\d)`) });
    await expect(taskButton).toBeVisible();
    // The card is narrow beside the Backlog lane: its epic label can sit at its center, so press near the corner.
    await taskButton.click({ position: { x: 12, y: 12 } });
    const answer = await openAnswer(page, publish);
    await expect(answer).toContainText('Which release plan should we use?');
    await page.screenshot({ path: testInfo.outputPath('pending-release-question.png') });
    await fillAnswer(answer, { choice: 'Plan A', text: 'Choose Plan A and publish after review.' });
    await send(page);
    await closeMessages(page);

    const completed = await waitResult;
    expect(completed.code, completed.stderr).toBe(0);
    expect(completed.stdout).toContain('Choose Plan A and publish after review.');
    // The card completes only once its final result is recorded and every planned result is delivered.
    cliOk(project, ['result', 'add', String(publish), '--final', '--summary', 'The release plan is confirmed.', '--actor', 'ai'], home);
    await expect.poll(() => JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task.taskStatus)
      .toBe('done');
    const shown = JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task;
    expect(shown).toMatchObject({ taskStatus: 'done', agentStatus: 'idle', pendingRequestId: null });
    expect(shown.acceptance).toEqual([{ id: 'AC-1', text: 'Release plan confirmed', done: true }]);

    const rejected = run(projectArgs(['edit', String(publish), '--title', 'AI changed Done']), home, work);
    expect(rejected.code).not.toBe(0);
    expect(rejected.stderr).toContain(`task #${publish} is done and read-only for agents`);
    expect(JSON.parse(cliOk(project, ['show', String(publish), '--json'], home).stdout).task.title)
      .toBe('Publish release');
  } finally {
    if (waiter && waiter.exitCode === null && waiter.signalCode === null) waiter.kill('SIGTERM');
    await stopServe(serve);
    removeHome(home);
  }
});
