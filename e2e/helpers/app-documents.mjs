import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';

// Writes a row of `app_documents`, the app-level settings of a data area, into its `agboard.db`
// (plain Node, so the screenshot and video scripts use it too). A data area that has no database
// yet gets one with the product's schema and stamps, read from the Rust source, so a test can
// prepare the settings before any server or command has run.
const database = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../src/foundation/database');

function stamp(name) {
  const source = readFileSync(path.join(database, 'mod.rs'), 'utf8');
  const found = source.match(new RegExp(`pub const ${name}: i64 = ([0-9_x]+);`));
  if (!found) throw new Error(`no ${name} in the database module`);
  return Number(found[1].replaceAll('_', ''));
}

/** Put `text` in row `id` of `app_documents` of the data area `home`, replacing the row when it exists. */
export function putAppDocument(home, id, text) {
  mkdirSync(home, { recursive: true });
  const file = path.join(home, 'agboard.db');
  const isNew = !existsSync(file);
  const db = new DatabaseSync(file);
  try {
    db.exec('PRAGMA busy_timeout = 5000');
    if (isNew) {
      db.exec('PRAGMA journal_mode = WAL');
      db.exec('BEGIN IMMEDIATE');
      db.exec(readFileSync(path.join(database, 'schema.sql'), 'utf8'));
      db.exec(`PRAGMA application_id = ${stamp('APPLICATION_ID')}`);
      db.exec(`PRAGMA user_version = ${stamp('SCHEMA_VERSION')}`);
      db.exec('COMMIT');
    }
    db.prepare('INSERT INTO app_documents (id, doc) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET doc = excluded.doc').run(
      id,
      text,
    );
  } finally {
    db.close();
  }
}

/** Mark the first-run guide of the data area `home` as skipped, so the board opens without it. */
export function skipGuideRow(home) {
  putAppDocument(home, 'onboarding', JSON.stringify({ formatVersion: 2, status: 'skipped' }));
}
