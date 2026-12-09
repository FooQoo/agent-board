import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { installFakeAgents, type FakeAgents } from '../../helpers/agents/install.mjs';
import { answerButton, fillAnswer, openAnswer, openMessageList, send } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { fillRequest, openAskAi, sendRequest } from '../../helpers/ask-ai';
import {
  cliBinary,
  cliOk,
  connectFixtureAgent,
  createEmptyProject,
  makeHome,
  projectId,
  removeHome,
  startServe,
  stopServe,
  workspace,
  type Serve,
} from '../../helpers/cli';
import { readProjectDocument, writeProjectDocument } from '../../helpers/project-row';
import { expect, test } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The stop-and-recovery flow, in one ordered smoke spec, on the shared fake `claude` (the card's agent) and fake
// `codex` (the agent that takes over) and the scripts `recovery-*` (see docs/dev/concepts/fake-agents.md).
//
// 1. A run ends with its acceptance condition unmet: the card and the log say why. With automatic recovery off, a
//    person chooses "Change agent and resume", Codex takes over with a note that names the condition, and the card
//    goes Done.
// 2. With automatic recovery on, the board resumes a second card once by itself, then asks a question because its
//    bound is used up; answering it with another agent completes the card.
// 3. A request whose planning session a person stops: the request screen shows the planning log and the reason, and
//    "Send again" plans it.
// 4. A run whose agent process crashes mid-turn shows why in its log, and the board restarts it in a new session
//    that completes the card.
// 5. A card whose agent reaches its usage limit is handed to the other agent by the board, with a note and a line in
//    its history. This comes last, because the first agent stays limited afterwards.
//
// The waits of the board are shortened, not waited for: `AGBOARD_RECOVERY_DELAY_SECS` and
// `AGBOARD_RECOVERY_SWITCH_DELAY_SECS` are 0 for this serve, and `agent-policy.json` turns automatic recovery off
// for the first step and back on.
test.use({ dropPlanPart: false });

const PROJECT = 'Recovery flow';
const DESCRIPTION = '---\nacceptance:\n  - id: AC-1\n    text: The work is complete.\n    done: false\n---\n\nDo the work.\n';

let home: string;
let fakeDir: string;
let fake: FakeAgents;
let serve: Serve;

const cli = (...args: string[]) => cliOk(PROJECT, args, home);
const policyFile = () => path.join(home, 'agent-policy.json');

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('smoke-recovery');
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-recovery-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  createEmptyProject(home, PROJECT);
  // The first card registers the project's first agent (`A-1`, Claude Code, as Settings would set it); a second
  // agent with the execution role and the Codex tool is the one that takes cards over.
  cli('add', 'Seed', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = workspace(PROJECT, home).folder;
  const agents = JSON.parse(readProjectDocument(agentsFile, 'agents') ?? '{}');
  agents.agents[0].tool = 'claude-code';
  agents.agents.push({ ...agents.agents[0], id: 'A-2', name: 'Codex agent', tool: 'codex', roles: { planning: false, execution: true } });
  agents.nextAgentId = 3;
  writeProjectDocument(agentsFile, 'agents', JSON.stringify(agents));
  serve = await startServe(home, 0, {
    env: { ...fake.env, AGBOARD_RECOVERY_DELAY_SECS: '0', AGBOARD_RECOVERY_SWITCH_DELAY_SECS: '0' },
  });
});

test.afterAll(async () => {
  await stopServe(serve);
  if (home) removeHome(home);
  if (fakeDir) rmSync(fakeDir, { recursive: true, force: true });
});

test('a stopped run shows why, is resumed by a person or by the board, and ends in Done', async ({ page }) => {
  test.setTimeout(240_000);
  fake.reset();
  await page.goto(new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href);
  await waitForSync(page);

  const lane = (name: string) => page.getByRole('region', { name });
  const details = page.getByRole('complementary', { name: 'Task details' });
  const cardId = (title: string) =>
    (JSON.parse(cli('ls', '--json').stdout).tasks as { id: number; title: string }[]).find((task) => task.title === title)!.id;
  const openCard = async (laneName: string, title: string) => {
    await lane(laneName).getByRole('button', { name: new RegExp(title) }).click({ position: { x: 12, y: 12 } });
    await expect(details.getByRole('heading', { level: 2 })).toBeVisible();
  };
  const closeDetails = async () => {
    await details.getByRole('button', { name: 'Close details' }).click();
    await expect(details.getByRole('heading', { level: 2 })).toHaveCount(0);
  };
  const runLog = page.getByRole('dialog', { name: /Run log/ });
  const closeLog = async () => {
    await runLog.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(runLog).toBeHidden();
  };
  // Runs the card in Todo with its agent and opens its log.
  const runNow = async (title: string) => {
    await openCard('Todo', title);
    await details.getByRole('button', { name: 'Run now' }).click();
    await expect(runLog.getByText(/Starting work on board task #\d+\./)).toBeVisible();
  };
  const expectHistory = async (title: string, laneName: string, lines: string[]) => {
    await openCard(laneName, title);
    await details.getByRole('tab', { name: 'History' }).click();
    for (const line of lines) await expect(details.getByText(line)).toBeVisible();
    await closeDetails();
  };

  await test.step('a run that ends with its condition unmet shows why on the card and in its log', async () => {
    writeFileSync(policyFile(), JSON.stringify({ autoRecovery: false }));
    fake.useScript('recovery-ends-early', 'claude');
    fake.useScript('recovery-finish', 'codex');
    cli('add', 'Ends early', '--assignee', 'ai', '--actor', 'human', `--desc=${DESCRIPTION}`);
    await expect(lane('Todo').getByRole('button', { name: /Ends early/ })).toBeVisible();
    await runNow('Ends early');
    await expect.poll(() => fake.hasMark('ended-early')).toBe(true);
    await expect(runLog.getByText('The run ended, but the acceptance conditions are not all met.', { exact: true })).toBeVisible();
    // The log is a modal dialog, so the board behind it is read after it closes.
    await closeLog();
    await expect(lane('Doing').getByText('Ended, conditions unmet')).toBeVisible();
    // Automatic recovery is off, so the board leaves the card for a person.
    expect(fake.launches('claude')).toHaveLength(1);
  });

  await test.step('a person changes the agent and resumes, and the other agent takes over with a fitting note', async () => {
    await openCard('Doing', 'Ends early');
    await details.getByRole('button', { name: 'Execution log' }).click();
    await expect(runLog.getByText('The run ended, but the acceptance conditions are not all met.', { exact: true })).toBeVisible();
    await runLog.getByRole('button', { name: /^Agent:/ }).click();
    await page.getByRole('radio', { name: /Codex agent/ }).click();
    await runLog.getByRole('button', { name: 'Change agent and resume' }).click();
    await expect(runLog.getByText(/Taking over board task #\d+\./)).toBeVisible();
    await closeLog();
    await expect(lane('Done').getByRole('button', { name: /Ends early/ })).toBeVisible();
    // The new session is a Codex one, and its first message says why the run stopped and which condition is unmet.
    expect(fake.launches('codex')).toHaveLength(1);
    expect(fake.launches('codex')[0].resumed).toBe(false);
    const first = fake.messages('codex')[0].text;
    expect(first).toContain('## Why the last run stopped');
    expect(first).toContain('- AC-1: The work is complete.');
    await expectHistory('Ends early', 'Done', [
      'Changed the agent from Agent to Codex agent.',
      'The run ended with acceptance conditions unmet (AC-1). The resume names them.',
      'The final result was recorded and every planned result was delivered.',
    ]);
  });

  await test.step('with automatic recovery on, the board resumes once by itself, then asks a question', async () => {
    rmSync(policyFile());
    cli('add', 'Keeps ending early', '--assignee', 'ai', '--actor', 'human', `--desc=${DESCRIPTION}`);
    const id = cardId('Keeps ending early');
    await expect(lane('Todo').getByRole('button', { name: /Keeps ending early/ })).toBeVisible();
    await runNow('Keeps ending early');
    await closeLog();
    // The board's retry is bound to one for this kind of stop; when it is used up the card asks a person.
    await expect(answerButton(page, id)).toBeVisible({ timeout: 60_000 });
    const question = await openAnswer(page, id);
    await expect(question.getByText(/Keeps ending early\) cannot move on by itself/)).toBeVisible();
    await expect(question.getByRole('radio', { name: 'Resume with Codex agent instead' })).toBeVisible();
    await expect(question.getByRole('radio', { name: 'Stop here' })).toBeVisible();
    await fillAnswer(question, { choice: 'Resume with Codex agent instead' });
    await send(page);
    await closeMessages(page);
    await expect(lane('Done').getByRole('button', { name: /Keeps ending early/ })).toBeVisible({ timeout: 60_000 });
    await expectHistory('Keeps ending early', 'Done', [
      'Retried automatically after the run stopped (it ended with acceptance conditions unmet), attempt 1 of 1.',
      'Changed the agent from Agent to Codex agent.',
    ]);
  });

  await test.step('a request whose planning a person stopped shows its log and the reason, and plans again', async () => {
    fake.useScript('stop-and-resume', 'claude');
    const composer = await openAskAi(page);
    await fillRequest(composer, 'Plan something small.');
    await sendRequest(composer);
    await page.getByRole('dialog', { name: 'Messages' }).getByRole('button', { name: /Plan something small\./ }).click();
    const planning = page.getByRole('region', { name: 'Planning of this request' });
    await expect(planning.getByText('A planning session is working on this request.', { exact: false })).toBeVisible();
    await planning.getByRole('button', { name: "Open the agent's log" }).click();
    // The planning log shows the session at work; the fake's mark says it reached the point where it waits.
    await expect(runLog.getByText('The agent is working', { exact: true })).toBeVisible();
    await expect.poll(() => fake.hasMark('working')).toBe(true);
    await runLog.getByRole('button', { name: 'Stop the run' }).click();
    await expect(runLog.getByText('You stopped this run.', { exact: true })).toBeVisible();
    await closeLog();
    // Closing the log closes Messages too, so the request is opened again from the list.
    const list = await openMessageList(page);
    await list.getByRole('tab', { name: /^Your requests/ }).click();
    await list.getByRole('button', { name: /Plan something small\./ }).click();
    await expect(planning.getByText('The planning session ended without a plan.', { exact: true })).toBeVisible();
    await expect(planning.getByText('You stopped the planning session.', { exact: true })).toBeVisible();
    // A person re-runs the plan: the same text goes out again, and this time the planning session files a card.
    fake.useScript('recovery-finish', 'claude');
    await planning.getByRole('button', { name: 'Send again' }).click();
    // Escape steps back from the request to the list, and closes the list.
    const messages = page.getByRole('dialog');
    await expect(async () => {
      if (await messages.isVisible()) await page.keyboard.press('Escape');
      await expect(messages).toBeHidden({ timeout: 1_000 });
    }).toPass();
    await expect(lane('Backlog').getByRole('button', { name: /Planned after the retry/ })).toBeVisible();
  });

  await test.step('a crashed run shows why in its log, and the board restarts it to completion', async () => {
    fake.useScript('recovery-crash', 'claude');
    cli('add', 'Crashes once', '--assignee', 'ai', '--actor', 'human', `--desc=${DESCRIPTION}`);
    await expect(lane('Todo').getByRole('button', { name: /Crashes once/ })).toBeVisible();
    // The log shows the agent's words when its turn goes on, so while the session holds it shows only that it works.
    await openCard('Todo', 'Crashes once');
    await details.getByRole('button', { name: 'Run now' }).click();
    await expect(runLog.getByText('The agent is working', { exact: true })).toBeVisible();
    await expect.poll(() => fake.hasMark('before-crash')).toBe(true);
    // The session holds before it crashes, so the board's restart plays the script that finishes the work.
    fake.useScript('recovery-finish', 'claude');
    fake.signal('crash');
    await expect(runLog.getByText(/the agent process ended during the turn/).first()).toBeVisible();
    await expect(runLog.getByText(/Taking over board task #\d+\./)).toBeVisible();
    await closeLog();
    await expect(lane('Done').getByRole('button', { name: /Crashes once/ })).toBeVisible({ timeout: 60_000 });
  });

  await test.step('a usage limit hands the card to the other agent, and the history says so', async () => {
    fake.useScript('usage-limit', 'claude');
    fake.useScript('recovery-ends-early', 'codex');
    cli('add', 'Hits the limit', '--assignee', 'ai', '--actor', 'human', `--desc=${DESCRIPTION}`);
    await expect(lane('Todo').getByRole('button', { name: /Hits the limit/ })).toBeVisible();
    await openCard('Todo', 'Hits the limit');
    await details.getByRole('button', { name: 'Run now' }).click();
    await expect(runLog).toBeVisible();
    await closeLog();
    // The third Codex launch and later ones are this card's (a retry may add more); one of them says why the agent changed.
    await expect.poll(() => fake.launches('codex').length, { timeout: 60_000 }).toBeGreaterThanOrEqual(3);
    await expect.poll(() => fake.messages('codex').slice(2).some((message) => message.text.includes('## Why the agent changed'))).toBe(true);
    await expectHistory('Hits the limit', 'Doing', [
      'Agent reached its usage limit, so the run continues with Codex agent in a new session, in the same worktree.',
    ]);
  });
});
