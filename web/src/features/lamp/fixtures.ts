// Fixed sessions for the Lamp stories and tests.
import type { LampSession, LampSnapshot } from './model';

/** The clock of the fixtures, in Unix milliseconds. */
export const NOW = Date.UTC(2026, 11, 28, 3, 0, 0);
const MIN = 60_000;
/** The board project the fixture chats belong to. */
export const PROJECT = 'p-agent-board';

function session(
  fields: Partial<LampSession> & Pick<LampSession, 'session' | 'state'>,
): LampSession {
  return {
    source: 'claude-code',
    project: 'agent-board',
    boardProject: PROJECT,
    title: null,
    reason: null,
    detail: null,
    agent: null,
    since: NOW - MIN,
    startedAt: NOW - 10 * MIN,
    subagents: [],
    ...fields,
  };
}

export const WAITING = session({
  session: 'w1',
  state: 'waiting',
  title: 'Fix the checkout page',
  project: 'shop',
  reason: 'permission',
  detail: 'Bash',
  since: NOW - 2 * MIN,
  startedAt: NOW - 14 * MIN,
});

export const DONE = session({
  session: 'd1',
  state: 'done',
  title: 'Write the release notes',
  since: NOW - 3 * MIN,
  startedAt: NOW - 25 * MIN,
});

export const AGED_DONE = session({
  session: 'd2',
  state: 'done',
  source: 'codex',
  title: 'Rename the settings keys',
  project: 'garden',
  since: NOW - 40 * MIN,
  startedAt: NOW - 70 * MIN,
});

export const WORKING = session({
  session: 'k1',
  state: 'working',
  title: 'Port the status board',
  reason: 'tool',
  detail: 'Edit',
  since: NOW - 4 * MIN,
  startedAt: NOW - 18 * MIN,
  subagents: [
    { type: 'Explore', since: NOW - 3 * MIN },
    { type: 'Explore', since: NOW - 2 * MIN },
    { type: 'Plan', since: NOW - MIN },
  ],
});

export const WORKING_UNNAMED = session({
  session: 'k2c9',
  state: 'working',
  source: 'codex',
  project: 'docs-site',
  reason: 'thinking',
  since: NOW - 30_000,
  startedAt: NOW - 90 * MIN,
});

export const BOARD: LampSnapshot = {
  now: NOW,
  sessions: [WORKING, WAITING, DONE, AGED_DONE, WORKING_UNNAMED],
};

/** A chat of another board project, waiting for the person. */
export const OTHER_WAITING = session({
  session: 'o1',
  state: 'waiting',
  project: 'knowledge',
  boardProject: 'p-knowledge',
  title: 'Draft the blog post',
  reason: 'reply',
  since: NOW - 4 * MIN,
});
