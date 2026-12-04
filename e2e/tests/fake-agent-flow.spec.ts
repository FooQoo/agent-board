import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { installFakeAgents, type FakeAgents } from '../helpers/agents/install.mjs';
import { fillRequest, openAskAi, sendRequest } from '../helpers/ask-ai';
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
} from '../helpers/cli';
import { expect, test } from '../helpers/fixtures';

// The smallest plan and run flow on the shared fake `claude` (helpers/agents, script `default`), with no real CLI:
// a request makes the planning session file a card, the card is sent to Todo and run, its scripted run log streams
// into the log dialog, and the session registers its result. See docs/dev/concepts/fake-agents.md.
test.use({ dropPlanPart: false });

const PROJECT = 'Fake flow';

let home: string;
let fakeDir: string;
let fake: FakeAgents;
let serve: Serve;

const cli = (...args: string[]) => cliOk(PROJECT, args, home);

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('fake-agent-flow');
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-fake-flow-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  createEmptyProject(home, PROJECT);
  // The first card registers the project's first agent; its tool is the fake `claude`, as Settings would set it.
  cli('add', 'Seed', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = path.join(workspace(PROJECT, home).folder, 'agents.json');
  const agents = JSON.parse(readFileSync(agentsFile, 'utf8'));
  for (const agent of agents.agents) agent.tool = 'claude-code';
  writeFileSync(agentsFile, JSON.stringify(agents));
  serve = await startServe(home, 0, { env: fake.env });
});

test.beforeEach(() => fake.reset());

test.afterAll(async () => {
  await stopServe(serve);
  if (home) removeHome(home);
  if (fakeDir) rmSync(fakeDir, { recursive: true, force: true });
});

test('a request is planned into a card by the script, and running the card streams its log and registers a result', async ({ page }) => {
  await page.goto(new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href);

  // The request starts the planning session of the fake; the script files one card in the Backlog.
  const composer = await openAskAi(page);
  await fillRequest(composer, 'Describe the project in one card.');
  await sendRequest(composer);
  // The sent request is shown in Messages, on "Your requests"; it reads Planned once the session has filed the card.
  const messages = page.getByRole('dialog', { name: 'Messages' });
  await expect(messages.getByRole('button', { name: /Describe the project in one card\. Planned/ })).toBeVisible();
  await messages.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(messages).toBeHidden();
  const backlog = page.getByRole('region', { name: 'Backlog' });
  const planned = backlog.getByRole('button', { name: /Planned by the fake agent/ });
  await expect(planned).toBeVisible();
  expect(fake.launches('claude')).toHaveLength(1);
  expect(fake.messages('claude')[0].text).toContain('Describe the project in one card.');

  // A person sends it to Todo and runs it.
  await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
  await backlog.getByRole('checkbox', { name: /^Select #\d+$/ }).click();
  await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
  const todo = page.getByRole('region', { name: 'Todo' });
  await todo.getByRole('button', { name: /Planned by the fake agent/ }).click();
  await page.getByRole('button', { name: 'Run now' }).click();

  // The scripted run log streams in order: a message, tool calls, and the closing message.
  const log = page.getByRole('dialog', { name: /Run log/ });
  await expect(log.getByText(/Starting work on card #\d+\./)).toBeVisible();
  await expect(log.getByText('The work is done.')).toBeVisible();

  // The session registered its result with the real command, and the card completed by itself.
  const done = page.getByRole('region', { name: 'Done' });
  await log.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(done.getByRole('button', { name: /Planned by the fake agent/ })).toBeVisible();
  const cardId = JSON.parse(cli('ls', '--json').stdout).tasks.find((task: { title: string }) => task.title === 'Planned by the fake agent').id;
  const results = JSON.parse(cli('result', 'ls', String(cardId), '--json').stdout);
  expect(JSON.stringify(results)).toContain('The fake agent did the work.');
  expect(fake.launches('claude')).toHaveLength(2);
});
