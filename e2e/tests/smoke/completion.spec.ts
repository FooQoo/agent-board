import { mkdtempSync, rmSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { installFakeAgents, type FakeAgents } from '../../helpers/agents/install.mjs';
import { answerButton, sendAnswer } from '../../helpers/answer';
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
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The request-to-done flow, in one ordered smoke spec, on the shared fake `claude` and the script
// `request-to-done` (see docs/dev/concepts/fake-agents.md): a request is planned into an epic with one Backlog
// card, a person sends it to Todo and runs the epic, the run delivers its results and asks a question, and the
// card goes Done by itself once the answer is given and the final result is recorded, which completes the epic.
// Last, a card without acceptance conditions is refused on its way to Todo, with the reason on screen.
test.use({ dropPlanPart: false });

const PROJECT = 'Completion flow';
const REQUEST = 'Deliver the request in one card.';
const CARD = 'Deliver the request';

let home: string;
let fakeDir: string;
let fake: FakeAgents;
let serve: Serve;

const cli = (...args: string[]) => cliOk(PROJECT, args, home);

test.beforeAll(async () => {
  test.setTimeout(180_000);
  home = makeHome('smoke-completion');
  fakeDir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-completion-'));
  fake = installFakeAgents(fakeDir, { binary: cliBinary() });
  createEmptyProject(home, PROJECT);
  // The first card registers the project's first agent; its tool is the fake `claude`, as Settings would set it.
  cli('add', 'Seed', '--assignee', 'ai', '--actor', 'human');
  connectFixtureAgent(home, PROJECT);
  const agentsFile = workspace(PROJECT, home).folder;
  const agents = JSON.parse(readProjectDocument(agentsFile, 'agents') ?? '{}');
  for (const agent of agents.agents) agent.tool = 'claude-code';
  writeProjectDocument(agentsFile, 'agents', JSON.stringify(agents));
  serve = await startServe(home, 0, { env: fake.env });
});

test.afterAll(async () => {
  await stopServe(serve);
  if (home) removeHome(home);
  if (fakeDir) rmSync(fakeDir, { recursive: true, force: true });
});

test('a request is planned, run, and completed by itself, and the requester sees the results', async ({ page }) => {
  test.setTimeout(120_000);
  fake.reset();
  fake.useScript('request-to-done');
  await page.goto(new URL(`/?project=${projectId(PROJECT, home)}`, serve.url).href);
  await waitForSync(page);

  const lane = (name: string) => page.getByRole('region', { name });
  const details = page.getByRole('complementary', { name: 'Task details' });
  const cardId = () =>
    (JSON.parse(cli('ls', '--json').stdout).tasks as { id: number; title: string }[]).find((task) => task.title === CARD)!.id;
  // The card is narrow beside the next lane and its epic label can sit at its center, so press near the corner.
  const openCard = async (laneName: string) => {
    await lane(laneName).getByRole('button', { name: new RegExp(CARD) }).click({ position: { x: 12, y: 12 } });
    await expect(details.getByRole('heading', { level: 2 })).toBeVisible();
  };
  const closeDetails = async () => {
    await details.getByRole('button', { name: 'Close details' }).click();
    // The panel stays on the PC board with a hint; it no longer shows a card.
    await expect(details.getByRole('heading', { level: 2 })).toHaveCount(0);
  };

  await test.step('a request makes the planning session file an epic with one Backlog card', async () => {
    const composer = await openAskAi(page);
    await fillRequest(composer, REQUEST);
    await sendRequest(composer);
    // The request is listed in Messages and reads Planned once the session has filed its plan.
    const messages = page.getByRole('dialog', { name: 'Messages' });
    await expect(messages.getByRole('button', { name: /Deliver the request in one card\. Planned/ })).toBeVisible();
    await messages.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(messages).toBeHidden();
    await expect(lane('Backlog').getByRole('button', { name: new RegExp(CARD) })).toBeVisible();
    expect(fake.messages('claude')[0].text).toContain(REQUEST);
  });

  await test.step('the planned card shows its acceptance condition and its two planned results', async () => {
    await openCard('Backlog');
    await details.getByRole('tab', { name: 'Conditions' }).click();
    await expect(details.getByText('The request is delivered.')).toBeVisible();
    await details.getByRole('tab', { name: 'Results' }).click();
    await expect(details.getByText('A first look at the work')).toBeVisible();
    await expect(details.getByText('The finished work')).toBeVisible();
    await expect(details.getByText('Not delivered')).toHaveCount(2);
    await closeDetails();
  });

  await test.step('a person sends the card to Todo', async () => {
    const backlog = lane('Backlog');
    await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
    // A card of an epic has no checkbox: the send takes its whole epic, so pressing the card picks the epic.
    await backlog.getByRole('button', { name: new RegExp(CARD) }).click({ position: { x: 12, y: 12 } });
    await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
    await expect(lane('Todo').getByRole('button', { name: new RegExp(CARD) })).toBeVisible();
  });

  await test.step('running the epic starts the agent and opens its log', async () => {
    await openCard('Todo');
    await details.getByRole('button', { name: 'Run epic' }).click();
    const log = page.getByRole('dialog', { name: /Run log/ });
    await expect(log.getByText(/Starting work on board task #\d+\./)).toBeVisible();
    await expect.poll(() => fake.hasMark('first-look')).toBe(true);
    await log.getByRole('button', { name: 'Close', exact: true }).click();
    await expect(log).toBeHidden();
  });

  await test.step('while the agent works, the card is Running in Doing and shows the first result', async () => {
    await expect(lane('Doing').getByRole('button', { name: /^#\d+ AI Running 0\/1 .*Deliver the request/ })).toBeVisible();
    await openCard('Doing');
    await details.getByRole('tab', { name: 'Results' }).click();
    await expect(details.getByText('A first look: the work has started.', { exact: true })).toBeVisible();
    await expect(details.getByText('In progress', { exact: true })).toBeVisible();
    await expect(details.getByText('Not delivered')).toHaveCount(1);
  });

  await test.step('with every condition met, a waiting question keeps the card out of Done', async () => {
    fake.signal('finish');
    await expect.poll(() => fake.hasMark('before-question')).toBe(true);
    await expect(answerButton(page, cardId())).toBeVisible();
    await expect(lane('Doing').getByRole('button', { name: new RegExp(`^#${cardId()} .*1/1 .*${CARD}`) })).toBeVisible();
    await expect(lane('Done').getByRole('button', { name: new RegExp(CARD) })).toHaveCount(0);
  });

  await test.step('answering on screen lets the agent finish, and the card goes Done by itself', async () => {
    await sendAnswer(page, cardId(), { choice: 'Plan A' });
    await closeMessages(page);
    await expect(lane('Done').getByRole('button', { name: new RegExp(CARD) })).toBeVisible();
    await expect(lane('Doing').getByRole('button', { name: new RegExp(CARD) })).toHaveCount(0);
    expect(fake.launches('claude')).toHaveLength(2);
  });

  await test.step('the requester sees both results, and every planned result is delivered', async () => {
    await openCard('Done');
    await details.getByRole('tab', { name: 'Results' }).click();
    await expect(details.getByText('A first look: the work has started.', { exact: true })).toBeVisible();
    await expect(details.getByText('The request is delivered.').first()).toBeVisible();
    await expect(details.getByText('Final', { exact: true }).first()).toBeVisible();
    await expect(details.getByText('Not delivered')).toHaveCount(0);
    await closeDetails();
  });

  await test.step('the epic is complete once its only card is Done', async () => {
    await openHeaderItem(page, 'Epics');
    const row = page.getByRole('list', { name: 'Epics in this project' }).getByRole('listitem').filter({ hasText: 'Request to done' });
    await expect(row).toContainText('Complete');
    await page.getByRole('button', { name: 'Back to board' }).click();
    await expect(lane('Todo')).toBeVisible();
  });

  await test.step('an AI card without acceptance conditions cannot be sent to Todo, and the reason shows', async () => {
    cli('add', 'Card without conditions', '--assignee', 'ai', '--actor', 'human', '--backlog');
    const backlog = lane('Backlog');
    await expect(backlog.getByRole('button', { name: /Card without conditions/ })).toBeVisible();
    await backlog.getByRole('button', { name: 'Select cards to send to Todo' }).click();
    await backlog.getByRole('checkbox', { name: /^Select #\d+$/ }).click();
    await backlog.getByRole('button', { name: 'Send to Todo (1)' }).click();
    await expect(page.getByText(/An AI card needs at least one acceptance condition first/)).toBeVisible();
    await expect(backlog.getByRole('button', { name: /Card without conditions/ })).toBeVisible();
    await expect(lane('Todo').getByRole('button', { name: /Card without conditions/ })).toHaveCount(0);
  });
});
