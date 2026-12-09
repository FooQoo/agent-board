import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';

/** The counters and the release version a project keeps in its row of the database. */
export interface ProjectRow {
  nextTaskId: number;
  nextQuestionId: number;
  releaseVersion: string | null;
}

/** The data area's database, next to `shared/`, for the project folder `shared/projects/<id>`. */
function open(folder: string): { db: DatabaseSync; id: string } {
  const db = new DatabaseSync(path.join(folder, '..', '..', '..', 'agboard.db'));
  db.exec('PRAGMA busy_timeout = 5000');
  return { db, id: path.basename(folder) };
}

/** The row of the project whose folder is `folder`. */
export function readProjectRow(folder: string): ProjectRow {
  const { db, id } = open(folder);
  try {
    return readRow(db, id);
  } finally {
    db.close();
  }
}

/**
 * Change the row of the project whose folder is `folder` and bump the project's revision in the same
 * transaction, as every board write does, so a running serve reloads the project.
 */
export function updateProjectRow(folder: string, changes: Partial<ProjectRow>): void {
  const { db, id } = open(folder);
  try {
    const current = readRow(db, id);
    const next = { ...current, ...changes };
    db.exec('BEGIN IMMEDIATE');
    db.prepare('UPDATE board_projects SET next_task_id = ?, next_question_id = ?, release_version = ? WHERE id = ?').run(
      next.nextTaskId,
      next.nextQuestionId,
      next.releaseVersion,
      id,
    );
    db.prepare(
      'INSERT INTO board_revisions (project_id, revision) VALUES (?, 1) ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1',
    ).run(id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/**
 * Replace every task state of the project whose folder is `folder` with `tasks`, the documents a task
 * once kept in `tasks/<id>/task.json`, and every message with `messages`, the text `qa/Q-<n>/QA.md` once
 * held, and drop its epic records (whose folders a seed removes), its periodic summaries, and the IDs
 * set aside, in one transaction that bumps the project's revision.
 */
export function replaceTaskRecords(
  folder: string,
  tasks: { id: number; doc: unknown }[],
  messages: { id: string; doc: string }[] = [],
): void {
  const { db, id } = open(folder);
  try {
    db.exec('BEGIN IMMEDIATE');
    db.prepare('DELETE FROM board_tasks WHERE project_id = ?').run(id);
    db.prepare('DELETE FROM board_epics WHERE project_id = ?').run(id);
    // The periodic summaries a notification test wrote, and the IDs set aside, which belong to the
    // messages replaced here: the next messages reuse those IDs.
    db.prepare('DELETE FROM board_summaries WHERE project_id = ?').run(id);
    db.prepare("DELETE FROM board_project_docs WHERE project_id = ? AND id = 'set_aside'").run(id);
    bump(db, `${id}/notify`);
    const insert = db.prepare('INSERT INTO board_tasks (project_id, id, doc) VALUES (?, ?, ?)');
    for (const task of tasks) insert.run(id, task.id, `${JSON.stringify(task.doc, null, 2)}\n`);
    db.prepare('DELETE FROM board_messages WHERE project_id = ?').run(id);
    const message = db.prepare('INSERT INTO board_messages (project_id, id, doc) VALUES (?, ?, ?)');
    for (const item of messages) message.run(id, item.id, item.doc);
    bump(db, id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/** The stored state of task `taskId`, as `tasks/<id>/task.json` once held it; `null` when it has none. */
export function readTaskRecord(folder: string, taskId: number): string | null {
  const { db, id } = open(folder);
  try {
    const row = db.prepare('SELECT doc FROM board_tasks WHERE project_id = ? AND id = ?').get(id, taskId) as
      | { doc: string }
      | undefined;
    return row?.doc ?? null;
  } finally {
    db.close();
  }
}

/** Replace the stored state of task `taskId` and bump the project's revision, as a board save does. */
export function writeTaskRecord(folder: string, taskId: number, doc: string): void {
  const { db, id } = open(folder);
  try {
    db.exec('BEGIN IMMEDIATE');
    db.prepare(
      'INSERT INTO board_tasks (project_id, id, doc) VALUES (?, ?, ?) ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc',
    ).run(id, taskId, doc);
    bump(db, id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/** The stored fields of epic `epicId`, as `epics/<id>/epic.json` once held them; `null` when it has none. */
export function readEpicRecord(folder: string, epicId: string): string | null {
  const { db, id } = open(folder);
  try {
    const row = db.prepare('SELECT doc FROM board_epics WHERE project_id = ? AND id = ?').get(id, epicId) as
      | { doc: string }
      | undefined;
    return row?.doc ?? null;
  } finally {
    db.close();
  }
}

/** Replace the stored fields of epic `epicId` and bump the project's revision, as a board save does. */
export function writeEpicRecord(folder: string, epicId: string, doc: string): void {
  const { db, id } = open(folder);
  try {
    db.exec('BEGIN IMMEDIATE');
    db.prepare(
      'INSERT INTO board_epics (project_id, id, doc) VALUES (?, ?, ?) ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc',
    ).run(id, epicId, doc);
    bump(db, id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/** A document of a whole project: `agents` (once `agents.json`) or `connections` (once `.internal/connections.json`). */
export type ProjectDocument = 'agents' | 'connections';

/** The stored text of the project document `name`; `null` when it has none. */
export function readProjectDocument(folder: string, name: ProjectDocument): string | null {
  const { db, id } = open(folder);
  try {
    const row = db.prepare('SELECT doc FROM board_project_docs WHERE project_id = ? AND id = ?').get(id, name) as
      | { doc: string }
      | undefined;
    return row?.doc ?? null;
  } finally {
    db.close();
  }
}

/** Replace (or, with `null`, delete) the project document `name` and bump the project's revision, as a board save does. */
export function writeProjectDocument(folder: string, name: ProjectDocument, doc: string | null): void {
  const { db, id } = open(folder);
  try {
    db.exec('BEGIN IMMEDIATE');
    if (doc === null) {
      db.prepare('DELETE FROM board_project_docs WHERE project_id = ? AND id = ?').run(id, name);
    } else {
      db.prepare(
        'INSERT INTO board_project_docs (project_id, id, doc) VALUES (?, ?, ?) ON CONFLICT (project_id, id) DO UPDATE SET doc = excluded.doc',
      ).run(id, name, doc);
    }
    bump(db, id);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/**
 * Replace the periodic summaries of the project whose folder is `folder` with `docs`, one JSON document each, and
 * move the project's summary revision, as the server does when it writes a summary.
 */
export function writeSummaries(folder: string, docs: string[]): void {
  const { db, id } = open(folder);
  try {
    db.exec('BEGIN IMMEDIATE');
    db.prepare('DELETE FROM board_summaries WHERE project_id = ?').run(id);
    const insert = db.prepare('INSERT INTO board_summaries (project_id, id, doc) VALUES (?, ?, ?)');
    for (const doc of docs) insert.run(id, (JSON.parse(doc) as { id: string }).id, doc);
    bump(db, `${id}/notify`);
    db.exec('COMMIT');
  } finally {
    db.close();
  }
}

/** The stored periodic summaries of the project whose folder is `folder`, as JSON documents. */
export function readSummaries(folder: string): string[] {
  const { db, id } = open(folder);
  try {
    const rows = db.prepare('SELECT doc FROM board_summaries WHERE project_id = ? ORDER BY id').all(id) as {
      doc: string;
    }[];
    return rows.map((row) => row.doc);
  } finally {
    db.close();
  }
}

function bump(db: DatabaseSync, id: string): void {
  db.prepare(
    'INSERT INTO board_revisions (project_id, revision) VALUES (?, 1) ON CONFLICT (project_id) DO UPDATE SET revision = revision + 1',
  ).run(id);
}

function readRow(db: DatabaseSync, id: string): ProjectRow {
  const row = db
    .prepare('SELECT next_task_id, next_question_id, release_version FROM board_projects WHERE id = ?')
    .get(id) as { next_task_id: number; next_question_id: number; release_version: string | null };
  return { nextTaskId: row.next_task_id, nextQuestionId: row.next_question_id, releaseVersion: row.release_version };
}
