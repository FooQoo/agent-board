import { spawnSync } from 'node:child_process';
import { answerButton, fillAnswer, openAnswer, send } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { fillRequest, openAskAi, requestField, sendRequest } from '../../helpers/ask-ai';
import { card, dragCardToLane, lane } from '../../helpers/board-ui';
import {
  cliBinary,
  cliCatalogOk,
  cliEnv,
  cliOk,
  listTasks,
  nextTaskId,
  projectId,
  resetAlphaBeta,
} from '../../helpers/cli';
import { expectHistoryNote } from '../../helpers/history';
import { expect, test as base, type Page, type Route } from '../../helpers/own-serve';
import { afterRender, waitForSync } from '../../helpers/ui';

// Several projects in one data area, shown by one serve. The CLI, the shared files, the HTTP server and the browser
// are real; the browser's requests are touched only where a test needs a slow or failing answer. Every test names
// its project, and the page URL (`?project=<ID>`) is what the screen shows. Each test has a data area and a serve
// of its own (helpers/own-serve.ts), with the backups `Alpha` and `Beta` in it, both with a card #1, #2 and #3.

const test = base.extend<{ projects: { home: string; alpha: string; beta: string } }>({
  projects: async ({ ownServe }, use) => {
    resetAlphaBeta(ownServe.home, ownServe.url);
    await use({ home: ownServe.home, alpha: projectId('Alpha', ownServe.home), beta: projectId('Beta', ownServe.home) });
  },
});

const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
// The project switcher is the first button of the header. An open dialog hides the page behind it from the
// accessibility tree, so while a dialog is open the button is found through the header's DOM, which works in every state.
const switcher = (page: Page) => page.locator('header .project-switcher');
const menuItem = (page: Page, name: string) => page.getByRole('menuitemradio', { name, exact: true });
const projectParam = (page: Page) => new URL(page.url()).searchParams.get('project');

async function choose(page: Page, name: string): Promise<void> {
  await switcher(page).click();
  await menuItem(page, name).click();
}

async function open(page: Page, id: string): Promise<void> {
  await page.goto(`/?project=${id}`);
  await waitForSync(page);
}

/** The text of every request the project holds, as one string. */
function requestsOf(project: string, home: string): string {
  return cliOk(project, ['message', 'ls', '--type', 'request', '--status', 'all', '--json'], home).stdout;
}

/** The project's snapshot from the CLI, without the time it was fetched. */
function snapshotOf(project: string, home: string): unknown {
  const result = spawnSync(cliBinary(), ['--project', project, 'snapshot', '--json'], {
    env: { ...process.env, AGBOARD_HOME: home, TZ: 'UTC' },
    encoding: 'utf8',
  });
  if (result.status !== 0) throw new Error(`snapshot of ${project} failed: ${result.stderr}`);
  const parsed = JSON.parse(result.stdout) as Record<string, unknown>;
  delete parsed.fetchedAt;
  return parsed;
}

/** Answers the question of a card from its dialog (the first option when it has options), and closes the list the dialog returns to. */
async function answerCard(page: Page, id: number, text: string): Promise<void> {
  const dialog = await openAnswer(page, id);
  const options = dialog.getByRole('radio');
  await fillAnswer(dialog, { text });
  if ((await options.count()) > 0) await options.first().check();
  await send(page);
  await closeMessages(page);
}

test('a new data area opens with no projects, and projects created by the CLI appear without a reload', async ({ page, ownServe }) => {
  await page.goto('/');
  await expect(page.getByText('No projects yet')).toBeVisible();
  await expect(page.getByText('Create a project using the CLI.')).toBeVisible();
  await expect(page.getByRole('contentinfo')).toContainText('No projects');
  await expect(switcher(page)).toHaveText('No projects');
  await expect(switcher(page)).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
  await expect(page).toHaveTitle('Agent Board');
  await expect.poll(() => projectParam(page)).toBeNull();

  await page.evaluate(() => {
    (window as unknown as { __opened: boolean }).__opened = true;
  });
  cliCatalogOk(['project', 'create', 'Alpha'], ownServe.home);

  // The first project is shown, and the URL names it without adding a history entry.
  await expect(switcher(page)).toHaveText('Alpha');
  await expect(page).toHaveTitle('Alpha - Agent Board');
  await expect(page.getByText('No tasks yet.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toBeEnabled();
  await expect.poll(() => projectParam(page)).toBe(projectId('Alpha', ownServe.home));
  expect(await page.evaluate(() => (window as unknown as { __opened?: boolean }).__opened)).toBe(true);

  // A project made later is listed, and does not take over the screen.
  cliCatalogOk(['project', 'create', 'Beta'], ownServe.home);
  await expect(switcher(page)).toHaveText('Alpha');
  await switcher(page).click();
  await expect(page.getByRole('menu').getByRole('menuitemradio')).toHaveText(['Alpha', 'Beta']);
  await expect(menuItem(page, 'Alpha')).toHaveAttribute('aria-checked', 'true');
  await expect(menuItem(page, 'Beta')).toHaveAttribute('aria-checked', 'false');
});

test('a same-named project cannot be made', async ({ page, ownServe }) => {
  cliCatalogOk(['project', 'create', 'Alpha'], ownServe.home);
  const again = spawnSync(cliBinary(), ['project', 'create', 'Alpha'], {
    env: { ...process.env, AGBOARD_HOME: ownServe.home },
    encoding: 'utf8',
  });
  expect(again.status).toBe(2);
  expect(again.stderr).toContain('already exists');
  await page.goto('/');
  await expect(switcher(page)).toHaveText('Alpha');
  await switcher(page).click();
  await expect(page.getByRole('menu').getByRole('menuitemradio')).toHaveText(['Alpha']);
});

test('task #1 and #2 of each project show their own content, and acting in one never changes the other', async ({ page, projects }) => {
  const { home, alpha } = projects;
  await open(page, alpha);
  await expect(page).toHaveTitle('Alpha - Agent Board');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await expect(task(page, 2)).toHaveText(/Alpha: choose the license/);
  // The card offers the button; the question is read in the dialog.
  await expect(await openAnswer(page, 2)).toContainText('Which license should Alpha use?');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('contentinfo')).toContainText('3 tasks');
  await task(page, 2).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Alpha: choose the license');

  const betaBefore = snapshotOf('Beta', home);
  const fresh = nextTaskId('Alpha', home);

  // Answer the pending request in Alpha with the board's own dialog.
  await answerCard(page, 2, 'Use the MIT license.');
  await expect(answerButton(page, 2)).toHaveCount(0);
  await expect(task(page, 2)).toContainText('Paused');
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('listitem').first()).toContainText('Use the MIT license.');
  expect(snapshotOf('Beta', home)).toEqual(betaBefore);

  // Create a card in Alpha from the CLI; it gets the next Alpha number and appears on the open board.
  cliOk('Alpha', ['add', 'Alpha: made on the page', '--assignee', 'ai', '--actor', 'human'], home);
  await expect(task(page, fresh)).toContainText('Alpha: made on the page');
  expect(snapshotOf('Beta', home)).toEqual(betaBefore);

  // Move #1, then archive #3.
  await dragCardToLane(page, task(page, 1), lane(page, 'Doing'));
  await expect(card(page, 'Doing', 1)).toBeVisible();
  expect(snapshotOf('Beta', home)).toEqual(betaBefore);
  await task(page, 3).click();
  await details(page).getByRole('button', { name: 'Archive task' }).click();
  await details(page).getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(task(page, 3)).toHaveCount(0);
  expect(snapshotOf('Beta', home)).toEqual(betaBefore);
  expect(listTasks('Alpha', home).map(({ id }) => id).sort()).toEqual([1, 2, fresh]);

  // Beta is exactly as it was, including its own #1, #2 and #3.
  await choose(page, 'Beta');
  await expect(switcher(page)).toHaveText('Beta');
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  await expect(await openAnswer(page, 2)).toContainText('Which database should Beta use?');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(task(page, 3)).toContainText('Beta: refactor the parser');
  await expect(page.getByRole('contentinfo')).toContainText('3 tasks');
  await expect(page.getByText('Alpha:')).toHaveCount(0);
  await expect(page.getByText('Use the MIT license.')).toHaveCount(0);

  // And acting in Beta leaves Alpha as it was.
  const alphaBefore = snapshotOf('Alpha', home);
  await answerCard(page, 2, 'Use plain files.');
  await expect(answerButton(page, 2)).toHaveCount(0);
  await expect(task(page, 2)).toContainText('Paused');
  expect(snapshotOf('Alpha', home)).toEqual(alphaBefore);
  expect(listTasks('Beta', home).find(({ id }) => id === 2)?.agentStatus).toBe('paused');
});

test('changes made to another project do not change what is shown or selected', async ({ page, projects }) => {
  const { home, alpha } = projects;
  await open(page, alpha);
  await task(page, 2).click();
  await expect(task(page, 2)).toHaveAttribute('aria-current', 'true');

  cliOk('Beta', ['add', 'Beta: added behind the back'], home);
  cliOk('Beta', ['mv', '1', 'doing'], home);
  cliOk('Beta', ['edit', '1', '--title', 'Beta: renamed task'], home);
  cliCatalogOk(['project', 'create', 'Gamma'], home);
  // The menu hears about the new project, which proves the page received the notifications.
  await switcher(page).click();
  await expect(page.getByRole('menu').getByRole('menuitemradio')).toHaveText(['Alpha', 'Beta', 'Gamma']);
  await page.keyboard.press('Escape');

  await expect(switcher(page)).toHaveText('Alpha');
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect(page.getByRole('contentinfo')).toContainText('3 tasks');
  await expect(task(page, 2)).toHaveAttribute('aria-current', 'true');
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Alpha: choose the license');
  await expect(page.getByText('Beta:')).toHaveCount(0);

  // A change to the shown project arrives live, also after the details are closed.
  cliOk('Alpha', ['edit', '1', '--title', 'Alpha: edited from the CLI'], home);
  await page.getByRole('button', { name: 'Close details' }).click();
  await expect(task(page, 1)).toContainText('Alpha: edited from the CLI', { timeout: 15_000 });
});

test('the menu switches projects: the selection clears, and the keyboard works', async ({ page, projects }) => {
  const { alpha, beta } = projects;
  await open(page, alpha);
  await task(page, 2).click();
  await expect(details(page).getByRole('heading', { level: 2 })).toBeVisible();

  await switcher(page).click();
  const menu = page.getByRole('menu', { name: 'Alpha' });
  await expect(menu).toBeVisible();
  await expect(menu).toContainText('Projects');
  // Only the current project is checked.
  await expect(menuItem(page, 'Alpha')).toHaveAttribute('aria-checked', 'true');
  await expect(menuItem(page, 'Beta')).toHaveAttribute('aria-checked', 'false');

  await menuItem(page, 'Beta').click();
  await expect(menu).toHaveCount(0);
  await expect(switcher(page)).toHaveText('Beta');
  await expect(page).toHaveTitle('Beta - Agent Board');
  await expect.poll(() => projectParam(page)).toBe(beta);
  await expect(details(page)).toContainText('Select a task to see its details.');
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveCount(0);
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  // The selected card carries aria-current; no card is selected in the other project.
  await expect(page.locator('[aria-current="true"]')).toHaveCount(0);

  // Choosing the project that is already shown changes nothing.
  await task(page, 2).click();
  await choose(page, 'Beta');
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Beta: pick the database');

  // Keyboard: Enter opens the menu with the focus on its first item; arrows move; Escape closes and gives the focus back.
  await switcher(page).focus();
  await page.keyboard.press('Enter');
  await expect(menuItem(page, 'Alpha')).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(menuItem(page, 'Beta')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(menuItem(page, 'Alpha')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(switcher(page)).toBeFocused();
  await expect.poll(() => projectParam(page)).toBe(beta);

  // ArrowDown on the button opens the menu too; Enter chooses the focused project.
  await page.keyboard.press('ArrowDown');
  await expect(menuItem(page, 'Alpha')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(switcher(page)).toHaveText('Alpha');
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
});

for (const kind of ['ask', 'delete'] as const) {
  test(`while a ${kind} form is open the menu is disabled, and it works again when the form is done`, async ({ page, projects }) => {
    const { alpha, beta } = projects;
    await open(page, alpha);
    let close: () => Promise<void>;
    if (kind === 'ask') {
      const dialog = await openAskAi(page);
      close = async () => {
        await dialog.getByRole('button', { name: 'Close', exact: true }).click();
      };
    } else {
      await task(page, 3).click();
      await details(page).getByRole('button', { name: 'Archive task' }).click();
      const confirm = details(page).getByRole('group', { name: /^Archive #3 / });
      await expect(confirm).toBeVisible();
      close = async () => {
        await confirm.getByRole('button', { name: 'Cancel' }).click();
      };
    }
    await expect(switcher(page)).toBeDisabled();
    await close();
    await expect(switcher(page)).toBeEnabled();
    await choose(page, 'Beta');
    await expect(switcher(page)).toHaveText('Beta');
    await expect.poll(() => projectParam(page)).toBe(beta);
  });
}

test('back and forward during a form are applied after it is done, and the form writes to the project it started in', async ({ page, projects }) => {
  const { home, alpha, beta } = projects;
  await open(page, alpha);
  await choose(page, 'Beta');
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  const alphaBefore = snapshotOf('Alpha', home);
  const posts: string[] = [];
  page.on('request', (request) => {
    if (request.method() === 'POST') posts.push(new URL(request.url()).pathname);
  });

  const create = await openAskAi(page);
  await fillRequest(create, 'Typed in Beta');
  // The browser walks the history back and forth several times while the form is open.
  await page.goBack();
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await page.goForward();
  await expect.poll(() => projectParam(page)).toBe(beta);
  await page.goBack();
  await expect.poll(() => projectParam(page)).toBe(alpha);
  // The form stays, with what was typed, on the project it was opened in.
  await expect(create).toBeVisible();
  await expect(requestField(create)).toHaveValue('Typed in Beta');
  await expect(switcher(page)).toHaveText('Beta');
  await expect(switcher(page)).toBeDisabled();

  await sendRequest(create);
  // Done: the latest URL (Alpha) is shown now.
  await expect(switcher(page)).toHaveText('Alpha');
  await expect(page).toHaveTitle('Alpha - Agent Board');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  expect(posts).toEqual([`/api/projects/${beta}/messages/requests`]);
  expect(requestsOf('Beta', home)).toContain('Typed in Beta');
  expect(snapshotOf('Alpha', home)).toEqual(alphaBefore);
});

test('a move and an answer made after the URL changed write to the project they started in', async ({ page, projects }) => {
  const { home, alpha } = projects;
  await open(page, alpha);
  await choose(page, 'Beta');
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  const alphaBefore = snapshotOf('Alpha', home);

  // A move made in Beta moves Beta's card #1, and the URL moving back to Alpha afterwards changes nothing there.
  await dragCardToLane(page, task(page, 1), lane(page, 'Doing'));
  await expect.poll(() => listTasks('Beta', home).find(({ id }) => id === 1)?.taskStatus).toBe('doing');
  await page.goBack();
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect(switcher(page)).toHaveText('Alpha');
  expect(listTasks('Alpha', home).find(({ id }) => id === 1)?.taskStatus).toBe('todo');
  expect(snapshotOf('Alpha', home)).toEqual(alphaBefore);

  // An answer sent in Beta goes to Beta's request, never to Alpha's card #2.
  await page.goForward();
  await expect(switcher(page)).toHaveText('Beta');
  const dialog = await openAnswer(page, 2);
  const options = dialog.getByRole('radio');
  if ((await options.count()) > 0) await options.first().check();
  await fillAnswer(dialog, { text: 'Beta answer.' });
  const answerResponse = page.waitForResponse((response) => response.url().includes(`/api/projects/${projects.beta}/messages/answers`));
  await send(page);
  expect((await answerResponse).status()).toBe(200);
  await closeMessages(page);
  expect(listTasks('Beta', home).find(({ id }) => id === 2)?.agentStatus).toBe('paused');
  expect(listTasks('Alpha', home).find(({ id }) => id === 2)?.awaitingAnswer).toBe(true);
  expect(snapshotOf('Alpha', home)).toEqual(alphaBefore);
});

test('a failed send keeps the input and the project; while sending the menu stays disabled', async ({ page, projects }) => {
  const { home, alpha } = projects;
  await open(page, alpha);
  await choose(page, 'Beta');
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  let mode: 'fail' | 'hold' | 'pass' = 'fail';
  let release: () => void = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route('**/api/projects/*/messages/requests', async (route: Route) => {
    if (route.request().method() !== 'POST') return route.fallback();
    if (mode === 'fail') {
      return route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { reason: 'The storage is busy.' } }) });
    }
    if (mode === 'hold') await held;
    return route.fallback();
  });

  const create = await openAskAi(page);
  await fillRequest(create, 'Kept request');
  const sendButton = create.getByRole('button', { name: 'Send request' });
  await sendButton.click();
  await expect(create.getByRole('alert')).toBeVisible();
  // Failure: the input is kept, the form stays on Beta, and the menu stays disabled.
  await expect(requestField(create)).toHaveValue('Kept request');
  await expect(switcher(page)).toHaveText('Beta');
  await expect(switcher(page)).toBeDisabled();
  expect(requestsOf('Beta', home)).not.toContain('Kept request');

  // Sending: the answer is slow; during it the URL changes and the form cannot be left.
  mode = 'hold';
  await sendButton.click();
  await expect(sendButton).toBeDisabled();
  await expect(switcher(page)).toBeDisabled();
  await page.goBack();
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect(switcher(page)).toHaveText('Beta');
  release();
  await expect(create).toHaveCount(0);
  // The request went to Beta; the screen then follows the URL to Alpha, which did not get it.
  await expect(switcher(page)).toHaveText('Alpha');
  expect(requestsOf('Beta', home)).toContain('Kept request');
  expect(requestsOf('Alpha', home)).not.toContain('Kept request');
  mode = 'pass';
});

test('a slow answer for a project that is no longer wanted never replaces the board that is shown', async ({ page, projects }) => {
  const { alpha, beta } = projects;
  await open(page, alpha);
  const boardPath = (id: string) => `**/api/projects/${id}/summary`;

  // Alpha -> Beta -> Alpha: Beta's board is slow; Alpha is shown again before it arrives.
  let betaCalls = 0;
  let betaAnswered = 0;
  let releaseBeta!: () => void;
  const betaGate = new Promise<void>((resolve) => {
    releaseBeta = resolve;
  });
  await page.route(boardPath(beta), async (route) => {
    betaCalls += 1;
    await betaGate;
    try {
      await route.fulfill({ response: await route.fetch() });
    } catch {
      // The page gave the read up.
    }
    betaAnswered += 1;
  });
  await choose(page, 'Beta');
  await expect.poll(() => betaCalls).toBeGreaterThan(0);
  await choose(page, 'Alpha');
  await expect(switcher(page)).toHaveText('Alpha');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  // Let the slow answer arrive now, and give the page the chance to draw it if it were going to.
  releaseBeta();
  await expect.poll(() => betaAnswered).toBeGreaterThanOrEqual(betaCalls);
  await afterRender(page);
  await expect(switcher(page)).toHaveText('Alpha');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await expect(page.getByText('Beta: benchmark the importer')).toHaveCount(0);
  await expect.poll(() => projectParam(page)).toBe(alpha);
});

test('a person answers on the page; the answer reaches the hook of that project only', async ({ page, projects }) => {
  const { home, alpha } = projects;
  const env = cliEnv(home, 'Alpha');

  // Another project changes: nothing of it reaches Alpha.
  cliOk('Beta', ['edit', '1', '--title', 'Beta: edited while Alpha is open'], home);

  // The person answers the request of Alpha's card #2 on the page.
  await open(page, alpha);
  await task(page, 2).click();
  await answerCard(page, 2, 'Use the MIT license, please.');
  await expect(answerButton(page, 2)).toHaveCount(0);

  const received = JSON.parse(spawnSync(cliBinary(), ['--project', 'Alpha', 'snapshot', '--json'], { env, encoding: 'utf8' }).stdout) as {
    project: { id: string; name: string };
    tasks: { id: number; agentStatus: string; history: { at: string; reason: string }[] }[];
  };
  expect(received.project).toMatchObject({ id: alpha, name: 'Alpha' });
  const answered = received.tasks.find(({ id }) => id === 2)!;
  expect(answered.agentStatus).toBe('paused');
  expectHistoryNote(answered.history.at(-1), ['Which license should Alpha use?', 'Use the MIT license, please.']);
  expect(JSON.stringify(received)).not.toContain('Beta');

  // The agent resumes; the hook hands over active progress for Alpha only. The hook carries the answer until the agent accepts it.
  cliOk('Alpha', ['state', '2', 'running', '--actor', 'ai', '--reason', 'Resuming with the MIT license.'], home);
  const hookContext = () => {
    const hook = spawnSync(cliBinary(), ['--project', 'Alpha', 'hook', '--agent', 'claude'], {
      env,
      encoding: 'utf8',
      input: JSON.stringify({ hook_event_name: 'PostToolUse' }),
    });
    expect(hook.status).toBe(0);
    return (JSON.parse(hook.stdout) as { hookSpecificOutput: { additionalContext: string } }).hookSpecificOutput.additionalContext;
  };
  const context = hookContext();
  expect(context.startsWith('AGBOARD_PROGRESS\n')).toBe(true);
  expect(context).toContain('Alpha: choose the license');
  expect(context).not.toContain('Beta');
  const progress = JSON.parse(context.slice('AGBOARD_PROGRESS\n'.length).split('\n\n')[0]) as {
    answers?: { id: string; tasks: number[]; text: string | null }[];
  };
  const answer = progress.answers?.find(({ tasks }) => tasks.includes(2));
  expect(answer?.text).toBe('Use the MIT license, please.');
  cliOk('Alpha', ['message', 'accept', answer!.id, '--actor', 'ai'], home);
  expect(hookContext()).not.toContain('Use the MIT license, please.');
});

test('the URL names the project: reload, back and forward reproduce it, tabs are independent, a rename keeps it', async ({ page, context, projects }) => {
  const { home, alpha, beta } = projects;
  // The first visit shows the first project and replaces the history entry instead of adding one.
  await page.goto('/');
  await expect(switcher(page)).toHaveText('Alpha');
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await page.goBack();
  await expect(page).toHaveURL('about:blank');
  await page.goForward();
  await expect(switcher(page)).toHaveText('Alpha');

  await choose(page, 'Beta');
  await expect(switcher(page)).toHaveText('Beta');
  await task(page, 2).click();
  await page.reload();
  await waitForSync(page);
  await expect(switcher(page)).toHaveText('Beta');
  await expect.poll(() => projectParam(page)).toBe(beta);
  // A reload does not keep the card selection of the board.
  await expect(details(page)).toContainText('Select a task to see its details.');

  await page.goBack();
  await expect(switcher(page)).toHaveText('Alpha');
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await page.goForward();
  await expect(switcher(page)).toHaveText('Beta');
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);

  // Two tabs of the same browser show different projects, with their own selections.
  const other = await context.newPage();
  await open(other, alpha);
  await expect(switcher(other)).toHaveText('Alpha');
  await task(other, 2).click();
  await task(page, 3).click();
  await expect(details(other).getByRole('heading', { level: 2 })).toHaveText('Alpha: choose the license');
  await expect(details(page).getByRole('heading', { level: 2 })).toHaveText('Beta: refactor the parser');
  await choose(other, 'Beta');
  await expect(switcher(other)).toHaveText('Beta');
  // The first tab did not follow, and the second tab's URL is its own.
  await expect(switcher(page)).toHaveText('Beta');
  await choose(page, 'Alpha');
  await expect(switcher(page)).toHaveText('Alpha');
  await expect(switcher(other)).toHaveText('Beta');
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await expect.poll(() => projectParam(other)).toBe(beta);

  // A rename: the tab that shows Alpha by its ID keeps showing the same project under the new name.
  cliOk('Alpha', ['project', 'rename', 'Alpha Renamed'], home);
  await expect(switcher(page)).toHaveText('Alpha Renamed');
  await expect(page).toHaveTitle('Alpha Renamed - Agent Board');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await expect.poll(() => projectParam(page)).toBe(alpha);
  await page.reload();
  await expect(switcher(page)).toHaveText('Alpha Renamed');
  await switcher(page).click();
  await expect(page.getByRole('menu').getByRole('menuitemradio')).toHaveText(['Alpha Renamed', 'Beta']);
  await page.keyboard.press('Escape');
  await other.close();
});

test('a board that cannot be loaded, a list that cannot be loaded and a bad URL can all be recovered from', async ({ page, projects }) => {
  const { alpha, beta } = projects;
  // The board of Beta fails: an explanation with Retry, and another project can be chosen.
  await open(page, alpha);
  let failing = true;
  await page.route(`**/api/projects/${beta}/summary`, async (route) => {
    if (failing) return route.fulfill({ status: 500, contentType: 'application/json', body: '{"error":{"code":"x"}}' });
    return route.fallback();
  });
  await choose(page, 'Beta');
  await expect(page.getByText('Could not load this board.')).toBeVisible();
  await expect(page.getByText('Try again, or switch to another project.')).toBeVisible();
  await expect(switcher(page)).toHaveText('Beta');
  await expect(page.getByRole('contentinfo')).toContainText('Not synced');
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
  // Retry while it still fails shows the same state; after it works, Retry loads the board.
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByText('Could not load this board.')).toBeVisible();
  failing = false;
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(task(page, 1)).toHaveText(/Beta: benchmark the importer/);
  await expect(page.getByText('Could not load this board.')).toHaveCount(0);
  await expect.poll(() => projectParam(page)).toBe(beta);

  // Failing again, switching to the other project recovers without a retry.
  failing = true;
  await page.reload();
  await expect(page.getByText('Could not load this board.')).toBeVisible();
  await choose(page, 'Alpha');
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await page.unroute(`**/api/projects/${beta}/summary`);

  // The list of projects cannot be loaded: Retry fetches it again.
  let listFails = true;
  await page.route('**/api/projects', async (route) => {
    if (listFails) return route.fulfill({ status: 500, contentType: 'application/json', body: '{"error":{"code":"x"}}' });
    return route.fallback();
  });
  await page.goto(`/?project=${alpha}`);
  await expect(page.getByText('Could not load the board.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
  listFails = false;
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  await page.unroute('**/api/projects');

  // A bad ID and an ID nobody has are not found, and are not replaced by another project.
  for (const bad of ['not-an-id', '00000000000000000000000000000000']) {
    await page.goto(`/?project=${bad}`);
    await expect(page.getByText('Project not found')).toBeVisible();
    await expect(page.getByText('It was deleted, or the URL is invalid. Choose another project from the menu.')).toBeVisible();
    await expect(switcher(page)).toHaveText('Choose a project');
    await expect.poll(() => projectParam(page)).toBe(bad);
    await expect(task(page, 1)).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
    await choose(page, 'Alpha');
    await expect(task(page, 1)).toHaveText(/Alpha: draft the release notes/);
  }
});
