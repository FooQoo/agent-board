import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { cli, cliOk, connectFixtureAgent, createEmptyProject, makeHome, removeHome, replaceFileAtomically, withDefaultCondition, workspace } from '../../helpers/cli';
import { expect, test } from '../../helpers/fixtures';
import { readTaskRecord, writeTaskRecord } from '../../helpers/project-row';

// The task files this version refuses, checked with the CLI only (no page): a task state of another format version is
// left out of the board and untouched, and a TASK.md whose history cannot be read is reported, shown without its history,
// and never written over. Each test makes a data area of its own with one project and deletes it.

const PROJECT = 'History Files';

interface TaskView {
  id: number;
  body: string;
  history: { at: string; reason: string }[];
}

interface Snapshot {
  tasks: TaskView[];
  problems: { file: string; field: string; reason: string }[];
}

/** A data area with one project and one AI card, and the commands that read it. */
async function withCard(title: string, check: (area: { id: number; snapshot: () => Snapshot; run: (args: string[]) => ReturnType<typeof cli>; taskFile: string; projectFolder: string }) => void): Promise<void> {
  const home = makeHome('history-files');
  try {
    createEmptyProject(home, PROJECT);
    const added = JSON.parse(
      cliOk(PROJECT, ['add', title, `--desc=${withDefaultCondition('History E2E body.')}`, '--assignee', 'ai', '--actor', 'human', '--json'], home).stdout,
    ) as { task: { id: number } };
    connectFixtureAgent(home, PROJECT);
    const id = added.task.id;
    const projectFolder = workspace(PROJECT, home).folder;
    const folder = path.join(projectFolder, 'tasks', String(id));
    check({
      id,
      snapshot: () => JSON.parse(cliOk(PROJECT, ['snapshot', '--json'], home).stdout) as Snapshot,
      run: (args) => cli(PROJECT, args, home),
      taskFile: path.join(folder, 'TASK.md'),
      projectFolder,
    });
  } finally {
    removeHome(home);
  }
}

const hash = (file: string): string => createHash('sha256').update(readFileSync(file)).digest('hex');

for (const version of [0, 1, 2, 4]) {
  test(`version-${version} task files are refused without changing any bytes`, async () => {
    await withCard('Unsupported old task', ({ id, snapshot, run, taskFile, projectFolder }) => {
      const metadata = JSON.parse(readTaskRecord(projectFolder, id) ?? '{}') as Record<string, unknown>;
      writeTaskRecord(projectFolder, id, `${JSON.stringify({ ...metadata, formatVersion: version }, null, 2)}\n`);
      const state = () => readTaskRecord(projectFolder, id);
      const before = [state(), hash(taskFile)];
      const result = snapshot();
      expect(result.tasks.some((task) => task.id === id)).toBe(false);
      expect(result.problems.some((problem) => problem.file.endsWith(`tasks/${id}/task.json`))).toBe(true);
      expect(run(['show', String(id), '--json']).code).not.toBe(0);
      expect([state(), hash(taskFile)]).toEqual(before);
    });
  });
}

for (const [name, record] of [
  ['unknown field', { at: '2026-10-15T00:00:00Z', reason: 'Work note', kind: 'agent' }],
  ['invalid timestamp', { at: 'not-a-timestamp', reason: 'Work note' }],
  ['empty reason', { at: '2026-10-15T00:00:00Z', reason: '' }],
] as const) {
  test(`invalid history ${name} is reported and refuses append without changing TASK.md`, async () => {
    await withCard(`Invalid history: ${name}`, ({ id, snapshot, run, taskFile }) => {
      replaceFileAtomically(taskFile, `---\nhistory: ${JSON.stringify([record])}\n---\n\nReadable body.`);
      const before = hash(taskFile);
      const result = snapshot();
      expect(result.problems.some((problem) => problem.file.endsWith(`tasks/${id}/TASK.md`) && problem.field.startsWith('history'))).toBe(true);
      const shown = result.tasks.find((task) => task.id === id);
      expect(shown?.body).toBe('Readable body.');
      expect(shown?.history).toEqual([]);
      expect(run(['history', 'add', String(id), '--reason', 'Must be refused']).code).not.toBe(0);
      expect(hash(taskFile)).toBe(before);
    });
  });
}
