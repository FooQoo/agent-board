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

function readRow(db: DatabaseSync, id: string): ProjectRow {
  const row = db
    .prepare('SELECT next_task_id, next_question_id, release_version FROM board_projects WHERE id = ?')
    .get(id) as { next_task_id: number; next_question_id: number; release_version: string | null };
  return { nextTaskId: row.next_task_id, nextQuestionId: row.next_question_id, releaseVersion: row.release_version };
}
