import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect } from '@playwright/test';
import { connectFixtureAgent, fixtureEnv, forgetFixtureConnections } from './fixture-agent.mjs';

export { connectFixtureAgent };

const here = path.dirname(fileURLToPath(import.meta.url));

/** The repository root (the parent of e2e/). */
export const repoRoot = path.resolve(here, '..', '..');
export const seedFile = path.resolve(here, '..', 'fixtures', 'agent-board.json');
const ptyAnswer = path.resolve(here, 'cli_pty_answer.py');
const serveCaughtUp = path.resolve(here, 'serve-caught-up.mjs');

/**
 * Backups of two projects, `Alpha` and `Beta`. Both have a card #1 and a card #2 with different content.
 * The fixtures keep the card IDs and history of the board they were taken from; `seedProject` writes them
 * into the shared folder in the current file format.
 */
export const alphaFixture = path.resolve(here, '..', 'fixtures', 'multi-project-a.json');
export const betaFixture = path.resolve(here, '..', 'fixtures', 'multi-project-b.json');

/** The project the main serve shows. Every helper takes the project explicitly; none has a default. */
export const mainProject = 'agent-board';

export function cliBinary(): string {
  return process.env.AGBOARD_E2E_BINARY ?? path.join(repoRoot, 'target', 'debug', 'agboard');
}

/*
 * Each Playwright worker has its own data area and its own main serve on a port the system picks; the worker
 * fixture in fixtures.ts sets them up and records them in the worker's environment. They are known only once the
 * worker runs, so the functions below are called inside a test or a hook, never at the top of a spec.
 */
const notInWorker = 'is not set; import test from helpers/fixtures';

/** The data directory of this worker, shared by its main serve and the CLI helper. */
export function mainHome(): string {
  const home = process.env.AGBOARD_E2E_HOME;
  if (!home) throw new Error(`AGBOARD_E2E_HOME ${notInWorker}`);
  return home;
}

/** The URL of this worker's main serve, such as `http://127.0.0.1:53124/`. */
export function mainUrl(): string {
  const url = process.env.AGBOARD_E2E_MAIN_URL;
  if (!url) throw new Error(`AGBOARD_E2E_MAIN_URL ${notInWorker}`);
  return url;
}

/** This worker's main serve without the trailing slash, as a browser sends it in `Origin`. */
export function mainOrigin(): string {
  return mainUrl().replace(/\/$/, '');
}

/** The port of this worker's main serve. */
export function mainPort(): number {
  return Number(new URL(mainUrl()).port);
}

/**
 * A fresh data area. Its first-run guide is marked skipped, so that the board tests
 * see the board as before the guide existed; the guide's own tests pass `unseen`.
 */
export function makeHome(label: string, guide: 'skipped' | 'unseen' = 'skipped'): string {
  const home = mkdtempSync(path.join(os.tmpdir(), `agent-board-e2e-${label}-`));
  if (guide === 'skipped') skipGuide(home);
  return home;
}

/** Marks a data area's first-run guide as skipped, so a test sees the board without the guide on top. */
export function skipGuide(home: string): void {
  const internal = path.join(home, 'shared', '.internal');
  mkdirSync(internal, { recursive: true });
  writeFileSync(
    path.join(internal, 'onboarding.json'),
    JSON.stringify({ formatVersion: 2, status: 'skipped' }),
  );
}

export function removeHome(home: string): void {
  forgetFixtureConnections(home);
  rmSync(home, { recursive: true, force: true });
}

export function cliEnv(home: string, project?: string): NodeJS.ProcessEnv {
  return fixtureEnv(home, project);
}

/**
 * The environment of an `agboard serve` the tests start. `AGBOARD_WATCH=poll` makes the serve poll the shared
 * folder instead of registering a macOS FSEvents watch, which can take tens of seconds per start.
 * `AGBOARD_RECOVERY_DELAY_SECS` keeps the board from resuming the stopped runs of earlier tests by
 * itself while a later test runs; the Rust tests cover automatic recovery.
 */
export function serveEnv(home: string): NodeJS.ProcessEnv {
  return { ...cliEnv(home), AGBOARD_WATCH: 'poll', AGBOARD_RECOVERY_DELAY_SECS: '86400' };
}

export interface CliResult {
  code: number;
  stdout: string;
  stderr: string;
}

/**
 * Run a project command, `agboard --project <project> <args>`, against `home` (the main home by default),
 * without a terminal. The project is always named by the caller.
 */
export function cli(project: string, args: string[], home: string = mainHome()): CliResult {
  return run(['--project', project, ...withTestDefaults(args)], home, project);
}

/** Run a whole-catalog command such as `project create NAME` or `project ls`, which takes no `--project`. */
export function cliCatalog(args: string[], home: string = mainHome()): CliResult {
  return run(withOwnFolder(args, home), home);
}

/**
 * `project create` binds the folder it runs in, and one folder belongs to one project. A helper that
 * creates several projects in one data area gives each its own folder inside that area.
 */
function withOwnFolder(args: string[], home: string): string[] {
  const at = args.findIndex((arg, index) => arg === 'project' && args[index + 1] === 'create');
  const name = args[at + 2];
  if (at < 0 || name === undefined || name.startsWith('-') || args.includes('--folder')) return args;
  const folder = mkdtempSync(path.join(home, 'folder-'));
  return [...args.slice(0, at + 3), '--folder', folder, ...args.slice(at + 3)];
}

function run(args: string[], home: string, project?: string): CliResult {
  const result = spawnSync(cliBinary(), args, {
    env: cliEnv(home, project),
    cwd: home,
    encoding: 'utf8',
    input: '',
  });
  if (result.error) throw result.error;
  return { code: result.status ?? -1, stdout: result.stdout, stderr: result.stderr };
}

/** Like `agboard`, but the command must succeed. */
export function cliOk(project: string, args: string[], home: string = mainHome()): CliResult {
  const result = cli(project, args, home);
  if (result.code !== 0) {
    throw new Error(`agboard --project ${project} ${args.join(' ')} exited ${result.code}: ${result.stderr}`);
  }
  return result;
}

/** Like `cliCatalog`, but the command must succeed. */
export function cliCatalogOk(args: string[], home: string = mainHome()): CliResult {
  const result = cliCatalog(args, home);
  if (result.code !== 0) throw new Error(`agboard ${args.join(' ')} exited ${result.code}: ${result.stderr}`);
  return result;
}

export interface ProjectJson {
  id: string;
  name: string;
  createdAt: string;
}

/** The projects from `agboard project ls --json`. */
export function listProjects(home: string = mainHome()): ProjectJson[] {
  return JSON.parse(cliCatalogOk(['project', 'ls', '--json'], home).stdout).projects;
}

/** The immutable ID of the project called `name`. */
export function projectId(name: string, home: string = mainHome()): string {
  const found = listProjects(home).find((project) => project.name === name);
  if (!found) throw new Error(`project "${name}" does not exist`);
  return found.id;
}

export interface WorkspaceJson {
  projectId: string;
  folder: string;
  readme: string;
  tasks: string;
  epics: string;
}

/** The shared folder of `project`, from `agboard workspace --json`. */
export function workspace(project: string, home: string = mainHome()): WorkspaceJson {
  return JSON.parse(cliOk(project, ['workspace', '--json'], home).stdout);
}

export interface TaskJson {
  id: number;
  title: string;
  taskStatus: 'backlog' | 'todo' | 'doing' | 'done';
  taskStatusChangedAt: string;
  assignee: 'ai' | 'human';
  agentStatus: 'idle' | 'running' | 'paused';
  awaitingAnswer: boolean;
  pendingReason: string | null;
  pendingRequestId: string | null;
  pendingChoices?: { id: string; label: string }[];
}

/** The cards of `project` from `agboard ls --json`. */
export function listTasks(project: string, home: string = mainHome()): TaskJson[] {
  return JSON.parse(cliOk(project, ['ls', '--json'], home).stdout).tasks;
}

/**
 * The ID the next card of `project` will get, read from the project's `project.json`. Card IDs are never
 * reused, so specs that create cards read this after the reset instead of assuming a number.
 */
export function nextTaskId(project: string, home: string = mainHome()): number {
  const file = path.join(workspace(project, home).folder, 'project.json');
  return (JSON.parse(readFileSync(file, 'utf8')) as { nextTaskId: number }).nextTaskId;
}

/**
 * The body a spec writes to a card. The CLI reads any Markdown as the body, so the text is passed as given,
 * with surrounding blank lines removed.
 */
export function taskBody(text: string): string {
  return text.trim();
}

/** Write a file the way the README asks people to: a temporary file in the same folder, renamed over the target. */
export function replaceFileAtomically(file: string, content: string, modified?: Date): void {
  const temp = path.join(path.dirname(file), `.tmp-${randomBytes(6).toString('hex')}`);
  writeFileSync(temp, content, 'utf8');
  // The time is set before the rename, so no reader ever sees the file with the time of this write.
  if (modified) utimesSync(temp, modified, modified);
  renameSync(temp, file);
}

/** Replace only the Markdown body of a task, keeping its TASK.md frontmatter (including history). */
export function replaceTaskBodyPreservingFrontmatter(file: string, body: string): void {
  const current = readFileSync(file, 'utf8');
  const match = current.match(/^---\n([\s\S]*?)\n---\n(?:\n)?[\s\S]*$/);
  if (!match) throw new Error(`${file} has no valid frontmatter to preserve`);
  replaceFileAtomically(file, `---\n${match[1]}\n---\n\n${taskBody(body)}\n`);
}

function writeJson(file: string, value: unknown, modified?: Date): void {
  replaceFileAtomically(file, `${JSON.stringify(value, null, 2)}\n`, modified);
}

function yamlScalar(value: unknown): string {
  if (value === null) return 'null';
  if (typeof value === 'string') return JSON.stringify(value);
  if (typeof value === 'number' || typeof value === 'boolean') return String(value);
  throw new Error(`Unsupported history value: ${JSON.stringify(value)}`);
}

function historyFrontmatter(events: Record<string, unknown>[]): string {
  const lines = ['history:'];
  for (const event of events) {
    let first = true;
    for (const [key, value] of Object.entries(event)) {
      if (key === 'choices' && Array.isArray(value)) {
        if (value.length === 0) {
          lines.push(`${first ? '  - ' : '    '}choices: []`);
        } else {
          lines.push(`${first ? '  - ' : '    '}choices:`);
          for (const choice of value) {
            const item = choice as Record<string, unknown>;
            lines.push(`      - id: ${yamlScalar(item.id)}`);
            lines.push(`        label: ${yamlScalar(item.label)}`);
          }
        }
      } else {
        lines.push(`${first ? '  - ' : '    '}${key}: ${yamlScalar(value)}`);
      }
      first = false;
    }
  }
  return lines.join('\n');
}

function taskMarkdown(description: string, events: Record<string, unknown>[], questions: string[] = []): string {
  const text = taskBody(description);
  const questionLines = questions.length ? `questions:\n${questions.map((id) => `  - ${id}`).join('\n')}\n` : '';
  const frontmatter = questionLines + historyFrontmatter(events);
  const match = text.match(/^---\n([\s\S]*?)\n---\n?([\s\S]*)$/);
  if (!match) return `---\n${frontmatter}\n---\n\n${text}`;
  const yaml = match[1].trimEnd();
  const body = match[2].replace(/^\n/, '');
  return `---\n${yaml}\n${frontmatter}\n---\n\n${body}`;
}

interface FixtureEvent { at: string; reason: string; }

interface FixtureTask {
  id: number;
  title: string;
  description: string;
  position: number;
  assignee: 'ai' | 'human';
  taskStatus: 'backlog' | 'todo' | 'doing' | 'done';
  taskStatusChangedAt: string;
  agentStatus: 'idle' | 'running' | 'paused';
  /** The card refers to an open question; the seed writes one for it. */
  awaitingAnswer?: boolean;
  pendingReason: string | null;
  pendingRequestId: string | null;
  pendingChoices?: { id: string; label: string }[];
  createdAt: string;
  updatedAt: string;
  agentStatusChangedAt: string;
  history: FixtureEvent[];
}

interface Fixture {
  board: { name: string; createdAt: string; nextTaskId: number };
  tasks: FixtureTask[];
}

/**
 * The serve pauses a running AI task in Doing whose start time and history are all older than the idle
 * limit (60 minutes) right after it starts. A running fixture card therefore starts now, so the sweep
 * leaves it running while a spec runs. Its history and updatedAt keep the fixture's times, which the
 * screen shows.
 */
function runStartedAt(item: FixtureTask): string {
  const running = item.assignee === 'ai' && item.taskStatus === 'doing' && item.agentStatus === 'running';
  return running ? new Date().toISOString().replace(/\.\d+Z$/, 'Z') : item.agentStatusChangedAt;
}

/** The task.json and TASK.md of one fixture card, in the current file format. A card that awaits an answer refers to `question`. */
function taskFilesFor(item: FixtureTask, question?: string): { task: Record<string, unknown>; markdown: string } {
  const history = item.history.map(({ at, reason }) => ({ at, reason }));
  const taskJson = {
    formatVersion: 3,
    id: item.id,
    title: item.title,
    assignee: item.assignee,
    epicId: null,
    taskStatus: item.taskStatus,
    taskStatusChangedAt: item.taskStatusChangedAt,
    // Waiting is derived from the open question the card refers to and never stored.
    agentStatus: item.agentStatus,
    position: item.position,
    draft: null,
    archivedAt: null,
    createdAt: item.createdAt,
    updatedAt: item.updatedAt,
    agentStatusChangedAt: runStartedAt(item),
    attachments: [],
    agentId: null,
    assignmentGeneration: 1,
    runConnectionId: null,
  };
  // An AI card in Todo or Doing needs an acceptance condition, so a fixture card that gives none gets one.
  const needsCondition = item.assignee === 'ai' && (item.taskStatus === 'todo' || item.taskStatus === 'doing');
  const description = needsCondition && !item.description.trimStart().startsWith('---')
    ? `${defaultAcceptanceBody}${item.description}`
    : item.description;
  const markdown = taskMarkdown(description, history, question ? [question] : []);
  // The board writes the digest of TASK.md into task.json on every save; a task.json without one is a task the
  // board never registered, which is loaded only with a valid acceptance condition. The fixture stands for saved cards.
  const contentDigest = createHash('sha256').update(markdown, 'utf8').digest('hex');
  return { task: { ...taskJson, contentDigest }, markdown };
}

/** `qa/Q-<n>/QA.md` with one open question for a fixture card that awaits an answer: frontmatter, then the Markdown body. */
function questionMarkdownFor(item: FixtureTask): string {
  const choices = item.pendingChoices?.length ? item.pendingChoices : [{ id: 'a', label: 'Plan A' }, { id: 'b', label: 'Plan B' }];
  const lines = ['---', 'from: ai', 'to: human', `tasks: [${item.id}]`, 'choices:'];
  for (const choice of choices) {
    lines.push(`- id: ${yamlScalar(choice.id)}`, `  label: ${yamlScalar(choice.label)}`);
  }
  lines.push('reply: null', 'withdrawnAt: null', `createdAt: ${item.agentStatusChangedAt}`, '---', '', item.pendingReason ?? 'Waiting for a decision.', '');
  return lines.join('\n');
}

/**
 * Write the cards of a fixture into `project`'s shared folder, replacing its tasks and epics and keeping the
 * project's identity. The project must already exist. The files are written directly, as a person would
 * edit TASK.md, and the CLI reads them back on the next command.
 */
export function seedProject(project: string, file: string, home: string = mainHome()): void {
  const folder = workspace(project, home).folder;
  const fixture = JSON.parse(readFileSync(file, 'utf8')) as Fixture;
  if (fixture.tasks.some((task) => task.assignee === 'ai') && !fixtureEnv(home, project).AGBOARD_CONNECTION_SECRET) {
    // This older data fixture writes tasks directly. Let the CLI register its first agent
    // before the fixture replaces the generated card and sets the fixture's task counter.
    const agents = JSON.parse(cliOk(project, ['agent', 'ls', '--json'], home).stdout).agents as {
      roles: { execution: boolean };
      archivedAt: string | null;
    }[];
    if (!agents.some((agent) => agent.roles.execution && agent.archivedAt === null)) {
      cliOk(project, ['add', 'Fixture agent setup'], home);
    }
    connectFixtureAgent(home, project);
  }
  rmSync(path.join(folder, 'tasks'), { recursive: true, force: true });
  rmSync(path.join(folder, 'epics'), { recursive: true, force: true });
  rmSync(path.join(folder, 'qa'), { recursive: true, force: true });
  // The IDs a person set aside belong to the messages that were removed, and the next messages reuse them.
  rmSync(path.join(folder, 'notify', 'messages-set-aside.json'), { force: true });
  // The periodic summaries a notification test wrote, and the version files a release test listed.
  for (const [dir, keep] of [[path.join(folder, 'notify'), /\.ldjson$/], [path.join(folder, 'docs', 'release'), /\.md$/]] as const) {
    if (!existsSync(dir)) continue;
    for (const name of readdirSync(dir)) if (keep.test(name) && name !== 'TEMPLATE.md') rmSync(path.join(dir, name), { force: true });
  }
  let nextQuestionId = 1;
  for (const item of fixture.tasks) {
    const dir = path.join(folder, 'tasks', String(item.id));
    mkdirSync(dir, { recursive: true });
    let question: string | undefined;
    if (item.awaitingAnswer) {
      question = `Q-${nextQuestionId++}`;
      const questionDir = path.join(folder, 'qa', question);
      mkdirSync(questionDir, { recursive: true });
      replaceFileAtomically(path.join(questionDir, 'QA.md'), questionMarkdownFor(item));
    }
    const { task, markdown } = taskFilesFor(item, question);
    // The screen shows the newer of task.json's updatedAt and TASK.md's modification time, so both files
    // carry the fixture's time and the seeded cards keep the times the specs expect. Each file has that
    // time when it appears: the version a serve compares ignores modification times, so a serve that read
    // TASK.md before a later touch would keep showing the time of the write.
    const at = new Date(item.updatedAt);
    writeJson(path.join(dir, 'task.json'), task, at);
    replaceFileAtomically(path.join(dir, 'TASK.md'), markdown, at);
  }
  const projectFile = path.join(folder, 'project.json');
  const current = JSON.parse(readFileSync(projectFile, 'utf8')) as Record<string, unknown>;
  const writtenBefore = statSync(projectFile).mtimeMs;
  // The versions a release test listed and its release version belong to that test, so the board starts without them.
  const { versions: _versions, releaseVersion: _releaseVersion, ...kept } = current;
  writeJson(projectFile, { ...kept, nextTaskId: fixture.board.nextTaskId, nextQuestionId });
  // A serve that polls compares modification times in whole seconds and then contents. Seeding the same
  // fixture again right after the previous seed rewrites every file to what it was, so the poll would find
  // nothing to report. A reload the previous seed had queued can still run while the tasks folder is
  // empty, and the serve would then keep the empty board. Giving project.json a later second makes the
  // poll report this write, and the reload that follows it reads the finished fixture.
  const later = new Date(Math.max(Date.now(), writtenBefore + 1000));
  utimesSync(projectFile, later, later);
}

/** Create `project` if it does not exist yet. */
export function ensureProject(project: string, home: string = mainHome()): void {
  if (!listProjects(home).some((existing) => existing.name === project)) {
    cliCatalogOk(['project', 'create', project], home);
  }
}

/**
 * Answer a "[y/N] " prompt of a human-only command (`rm`, `project rm`) the way a person at a terminal
 * would. Runs `agboard` on a pseudo-terminal through a small Python helper, because Node cannot allocate one.
 */
export function cliOnTerminal(
  project: string,
  answer: string,
  args: string[],
  home: string = mainHome(),
): CliResult {
  const result = spawnSync('python3', [ptyAnswer, answer, cliBinary(), '--project', project, ...args], {
    env: cliEnv(home),
    cwd: home,
    encoding: 'utf8',
  });
  if (result.error) throw result.error;
  return { code: result.status ?? -1, stdout: result.stdout, stderr: result.stderr };
}

/**
 * Put `project` back to the version-two Agent Board fixture. The project keeps its ID; its tasks and epics are
 * replaced by the fixture's cards.
 */
export function resetBoard(project: string, home: string = mainHome()): void {
  restoreProject(project, seedFile, home);
}

/**
 * Put `project` back to the fixture in `file`, then wait for the serve that shows `home` to show it. A project
 * that does not exist is created first; an existing one keeps its ID and gets the fixture's cards. The main
 * data area's serve is known; a group with a serve of its own passes `serveUrl`.
 */
export function restoreProject(project: string, file: string, home: string = mainHome(), serveUrl?: string): void {
  ensureProject(project, home);
  seedProject(project, file, home);
  const url = serveUrl ?? (home === process.env.AGBOARD_E2E_HOME ? process.env.AGBOARD_E2E_MAIN_URL : undefined);
  if (url) waitForServeToShow(url, project, file, projectId(project, home));
}

/**
 * Block until the serve at `url` shows the cards of `file` in `project`. The serve learns of the rewritten
 * files from its watcher, so a page opened straight after a reset could still load the previous test's board.
 */
function waitForServeToShow(url: string, project: string, file: string, id: string): void {
  const fixture = JSON.parse(readFileSync(file, 'utf8')) as Fixture;
  const tasks = fixture.tasks.map(({ id, title, taskStatus, agentStatus, updatedAt }) => ({ id, title, taskStatus, agentStatus, updatedAt }));
  const result = spawnSync(process.execPath, [serveCaughtUp], {
    input: JSON.stringify({ url, project, id, tasks }),
    encoding: 'utf8',
    timeout: 30_000,
  });
  if (result.status !== 0) throw new Error(result.stderr || `waiting for the serve failed: ${result.error ?? result.status}`);
}

/** Delete `project` and its cards the way a person does: with a `y` on a terminal. */
export function removeProject(project: string, home: string = mainHome()): void {
  const result = cliOnTerminal(project, 'y', ['project', 'rm'], home);
  if (result.code !== 0) throw new Error(`deleting ${project} failed: ${result.stdout}${result.stderr}`);
  forgetFixtureConnections(home, project);
}

/** Leave exactly `Alpha` and `Beta` in `home`, each restored from its backup and shown by the serve at `serveUrl`. */
export function resetAlphaBeta(home: string, serveUrl?: string): void {
  for (const project of listProjects(home)) {
    if (project.name !== 'Alpha' && project.name !== 'Beta') removeProject(project.name, home);
  }
  restoreProject('Alpha', alphaFixture, home, serveUrl);
  restoreProject('Beta', betaFixture, home, serveUrl);
}

/** The TASK.md text of a card with one open acceptance condition and nothing else. */
export const defaultAcceptanceBody =
  '---\nacceptance:\n  - id: AC-1\n    text: It works.\n    done: false\n---\n';

/** The text with one open acceptance condition added when its front matter has no `acceptance` key. */
export function withDefaultCondition(text: string): string {
  const frontmatter = text.match(/^---\n([\s\S]*?)\n---(?:\n|$)/);
  if (!frontmatter) return `${defaultAcceptanceBody}${text}`;
  if (/^acceptance:/m.test(frontmatter[1])) return text;
  const condition = defaultAcceptanceBody.replace(/^---\n/, '').replace(/---\n$/, '');
  return `---\n${condition}${text.slice(4)}`;
}

function withTestDefaults(args: string[]): string[] {
  const result = [...args];
  const command = result[0];
  // A card the tests add is the person's own, so it is not an AI draft and can move at once.
  if (command === 'add' && !result.includes('--assignee')) result.push('--assignee', 'ai');
  if (command === 'add' && !result.includes('--actor')) result.push('--actor', 'human');
  // An AI card straight in Todo needs an acceptance condition, so a card added without a
  // description gets the smallest valid one. A Backlog card and a person's card need none.
  const hasDescription = result.some(
    (arg) => arg === '--desc' || arg === '--desc-file' || arg.startsWith('--desc='),
  );
  const forPerson = result.some((arg, index) => arg === '--assignee' && result[index + 1] === 'human');
  const needsCondition = command === 'add' && !forPerson && !result.includes('--backlog');
  if (needsCondition && !hasDescription) {
    result.push(`--desc=${defaultAcceptanceBody}`);
  } else if (needsCondition) {
    // A description given inline that states no conditions of its own keeps its text and gains one condition.
    const index = result.findIndex((arg) => arg === '--desc' || arg.startsWith('--desc='));
    if (index >= 0) {
      const inline = result[index].startsWith('--desc=');
      const value = inline ? result[index].slice('--desc='.length) : result[index + 1];
      if (value !== undefined && value !== '-') {
        const withCondition = withDefaultCondition(value);
        if (inline) result[index] = `--desc=${withCondition}`;
        else result[index + 1] = withCondition;
      }
    }
  }
  if ((command === 'mv' || command === 'state') && !result.includes('--actor')) {
    result.push('--actor', command === 'state' ? 'ai' : 'human');
  }
  return result;
}

/** A project with no cards. */
export function createEmptyProject(home: string, name: string): void {
  cliCatalogOk(['project', 'create', name], home);
}

async function portIsFree(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const server = net.createServer();
    server.once('error', () => resolve(false));
    server.once('listening', () => server.close(() => resolve(true)));
    server.listen(port, '127.0.0.1');
  });
}

export interface Serve {
  process: ChildProcess;
  port: number;
  url: string;
}

/**
 * How long a serve may take to start. Registering the file watch can take tens of seconds on macOS, and longer
 * while several workers start their serves at once.
 */
export const serveStartTimeout = 90_000;

/**
 * The address on the startup line, `{"url":"http://127.0.0.1:<port>/"}`, which `agboard --json serve` prints once
 * it has bound its port.
 */
function readStartupUrl(child: ChildProcess, stderr: () => string): Promise<string> {
  return new Promise((resolve, reject) => {
    let buffer = '';
    const finish = (settle: () => void) => {
      clearTimeout(timer);
      child.stdout?.off('data', onData);
      child.off('exit', onExit);
      // Keep draining stdout so the serve never blocks on a full pipe.
      child.stdout?.resume();
      settle();
    };
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
      finish(() => reject(new Error(`agboard serve printed no address within ${serveStartTimeout} ms: ${stderr()}`)));
    }, serveStartTimeout);
    const onExit = (code: number | null) => finish(() => reject(new Error(`agboard serve exited with ${code}: ${stderr()}`)));
    const onData = (chunk: Buffer) => {
      buffer += chunk.toString('utf8');
      const newline = buffer.indexOf('\n');
      if (newline < 0) return;
      const line = buffer.slice(0, newline);
      finish(() => {
        try {
          resolve((JSON.parse(line) as { url: string }).url);
        } catch {
          reject(new Error(`agboard serve printed an unexpected startup line: ${line}`));
        }
      });
    };
    child.stdout?.on('data', onData);
    child.once('exit', onExit);
  });
}

async function waitForHealth(url: string, child: ChildProcess): Promise<void> {
  await expect
    .poll(
      async () => {
        if (child.exitCode !== null) throw new Error(`agboard serve exited with ${child.exitCode}`);
        try {
          return (await fetch(`${url}api/health`)).ok;
        } catch {
          return false; // not answering yet
        }
      },
      { timeout: serveStartTimeout, message: `agboard serve did not answer at ${url}` },
    )
    .toBe(true);
}

/**
 * Start `agboard serve` on `home` and wait until it answers. It listens on a port the system picks (`--port 0`),
 * read back from its startup line. A spec that restarts a serve under an open page passes the earlier serve's
 * port, so the page reconnects to the same address. `options.env` is added to the serve's environment: pass
 * `fake.env` (see helpers/agents/install.mjs) so the serve finds the fake agent CLIs first on its PATH, and never
 * change `process.env.PATH` of the test process.
 */
export async function startServe(home: string, port = 0, options: { env?: NodeJS.ProcessEnv } = {}): Promise<Serve> {
  if (port !== 0 && !(await portIsFree(port))) throw new Error(`port ${port} is already in use`);
  const child = spawn(cliBinary(), ['--json', 'serve', '--port', String(port)], {
    env: { ...serveEnv(home), ...options.env },
    cwd: home,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let stderr = '';
  child.stderr?.on('data', (chunk: Buffer) => {
    if (stderr.length < 8_000) stderr += chunk.toString('utf8');
  });
  const url = await readStartupUrl(child, () => stderr);
  await waitForHealth(url, child);
  return { process: child, port: Number(new URL(url).port), url };
}

/** Stop a serve this process started and wait for it to exit. */
export async function stopServe(serve: Serve | undefined): Promise<void> {
  const child = serve?.process;
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  const exited = new Promise<void>((resolve) => child.once('exit', () => resolve()));
  child.kill('SIGTERM');
  // A serve that does not exit on SIGTERM within 5 seconds is killed; the exit is what is awaited.
  const forceKill = setTimeout(() => child.kill('SIGKILL'), 5_000);
  await exited;
  clearTimeout(forceKill);
}

/** A request for `message ask --questions-json`: one question and two choices. */
export function decisionJson(question: string): string {
  return JSON.stringify({
    questions: [{
      body: question,
      choices: [
        { id: 'a', label: 'Plan A' },
        { id: 'b', label: 'Plan B' },
      ],
    }],
  });
}

/** A request with one question, in the shape `message ask --questions-json` reads. */
export function questionJson(question: string, choices: { id: string; label: string }[]): string {
  return JSON.stringify({ questions: [{ body: question, choices }] });
}

/** `message ask` arguments that make task `id` wait on one question without waiting for its answer. */
export function askArgs(id: number | string, request: string): string[] {
  return ['message', 'ask', '--actor', 'ai', '--task', String(id), '--no-wait', '--kind', 'decision', '--questions-json', request];
}
