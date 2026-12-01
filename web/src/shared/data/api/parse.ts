// Parsers of the Summary and the SSE `changed` payload. They accept exactly the contract's
// shape and throw `ContractError` for anything else, so a cache never holds a half-valid value.
import type {
  Change,
  ChangedEvent,
  Facet,
  Summary,
  SummaryEpic,
  SummaryProblem,
  Message,
  MessagePlan,
  SummaryQuestion,
  SummaryTask,
} from './contracts';
import { bool, exact, fail, int, list, nullableStr, oneOf, str } from './guards';

const STATUSES = ['backlog', 'todo', 'doing', 'done'] as const;
const RUN_STATES = ['idle', 'running', 'paused'] as const;
const RUN_REASONS = [
  'not_run',
  'queued',
  'slot_wait',
  'workspace_wait',
  'awaiting_answer',
  'stopped_by_person',
  'retry_wait',
  'rate_limited',
  'auth_required',
  'failed',
  'ended_unmet',
  'denied',
  'stalled',
] as const;
const RUN_SOURCES = ['stored', 'scheduler'] as const;
const ASSIGNEES = ['ai', 'human'] as const;
const RESOURCES = ['task', 'epic', 'project', 'messages'] as const;
const DRAFTS = ['human'] as const;
const FACETS = ['summary', 'request', 'document', 'history', 'deleted', 'runState'] as const;

const TASK_FIELDS = [
  'id',
  'title',
  'taskStatus',
  'agentStatus',
  'awaitingAnswer',
  'assignee',
  'draft',
  'position',
  'epicId',
  'acceptance',
  'acceptanceError',
  'plannedVersion',
  'createdAt',
  'updatedAt',
  'pendingRequestId',
  'pendingReason',
  'pendingChoices',
  'taskStatusChangedAt',
  'agentStatusChangedAt',
  'detailVersions',
];

function parseTask(value: unknown, path: string): SummaryTask {
  const o = exact(value, path, TASK_FIELDS, [
    'onboardingSample',
    'questionIds',
    'openQuestionIds',
    'externalEdit',
    'assignedAgent',
    'runState',
  ]);
  const acceptance = exact(o.acceptance, `${path}.acceptance`, ['done', 'total']);
  const versions = exact(o.detailVersions, `${path}.detailVersions`, ['document', 'history']);
  const task: SummaryTask = {
    id: int(o.id, `${path}.id`, 1),
    title: str(o.title, `${path}.title`),
    taskStatus: oneOf(o.taskStatus, `${path}.taskStatus`, STATUSES),
    agentStatus: oneOf(o.agentStatus, `${path}.agentStatus`, RUN_STATES),
    awaitingAnswer: bool(o.awaitingAnswer, `${path}.awaitingAnswer`),
    assignee: oneOf(o.assignee, `${path}.assignee`, ASSIGNEES),
    draft: draft(o.draft, `${path}.draft`),
    position: int(o.position, `${path}.position`, Number.MIN_SAFE_INTEGER),
    epicId: nullableStr(o.epicId, `${path}.epicId`),
    acceptance: {
      done: int(acceptance.done, `${path}.acceptance.done`),
      total: int(acceptance.total, `${path}.acceptance.total`),
    },
    acceptanceError: bool(o.acceptanceError, `${path}.acceptanceError`),
    plannedVersion: nullableStr(o.plannedVersion, `${path}.plannedVersion`),
    createdAt: str(o.createdAt, `${path}.createdAt`),
    updatedAt: str(o.updatedAt, `${path}.updatedAt`),
    pendingRequestId: nullableStr(o.pendingRequestId, `${path}.pendingRequestId`),
    pendingReason: nullableStr(o.pendingReason, `${path}.pendingReason`),
    pendingChoices: list(o.pendingChoices, `${path}.pendingChoices`, (v, p) => {
      const c = exact(v, p, ['id', 'label']);
      return { id: str(c.id, `${p}.id`), label: str(c.label, `${p}.label`) };
    }),
    taskStatusChangedAt: str(o.taskStatusChangedAt, `${path}.taskStatusChangedAt`),
    agentStatusChangedAt: str(o.agentStatusChangedAt, `${path}.agentStatusChangedAt`),
    detailVersions: {
      document: str(versions.document, `${path}.detailVersions.document`),
      history: str(versions.history, `${path}.detailVersions.history`),
    },
  };
  if (o.assignedAgent !== undefined) {
    const field = `${path}.assignedAgent`;
    const agent = exact(o.assignedAgent, field, ['id', 'name']);
    task.assignedAgent = {
      id: str(agent.id, `${field}.id`),
      name: str(agent.name, `${field}.name`),
    };
  }
  if (o.runState !== undefined) {
    const field = `${path}.runState`;
    const r = exact(
      o.runState,
      field,
      ['state', 'reason', 'since', 'retryAt', 'startable', 'source'],
      ['detail'],
    );
    task.runState = {
      state: oneOf(r.state, `${field}.state`, RUN_STATES),
      reason: r.reason === null ? null : oneOf(r.reason, `${field}.reason`, RUN_REASONS),
      since: nullableStr(r.since, `${field}.since`),
      retryAt: nullableStr(r.retryAt, `${field}.retryAt`),
      startable: bool(r.startable, `${field}.startable`),
      source: oneOf(r.source, `${field}.source`, RUN_SOURCES),
    };
    if (r.detail !== undefined) task.runState.detail = str(r.detail, `${field}.detail`);
  }
  if (o.externalEdit !== undefined) {
    task.externalEdit = bool(o.externalEdit, `${path}.externalEdit`);
  }
  // The question lists come from servers that keep project questions; a mock may leave them out.
  for (const field of ['questionIds', 'openQuestionIds'] as const) {
    if (o[field] !== undefined) task[field] = list(o[field], `${path}.${field}`, str);
  }
  if (o.onboardingSample !== undefined) {
    const s = exact(o.onboardingSample, `${path}.onboardingSample`, ['runId', 'ordinal']);
    task.onboardingSample = {
      runId: str(s.runId, `${path}.onboardingSample.runId`),
      ordinal: int(s.ordinal, `${path}.onboardingSample.ordinal`, 1),
    };
  }
  return task;
}

/** The owner of a draft, or `null` when the card or epic is not a draft. */
function draft(value: unknown, path: string) {
  return value === null ? null : oneOf(value, path, DRAFTS);
}

function parseEpic(value: unknown, path: string): SummaryEpic {
  const o = exact(value, path, [
    'id',
    'name',
    'color',
    'draft',
    'waves',
    'wavesError',
    'progress',
    'detailVersions',
  ]);
  const p = exact(
    o.progress,
    `${path}.progress`,
    ['todo', 'doing', 'done', 'archived', 'total'],
    ['backlog'],
  );
  const v = exact(o.detailVersions, `${path}.detailVersions`, ['document']);
  return {
    id: str(o.id, `${path}.id`),
    name: str(o.name, `${path}.name`),
    color: str(o.color, `${path}.color`),
    draft: draft(o.draft, `${path}.draft`),
    waves: list(o.waves, `${path}.waves`, (wave, p) => list(wave, p, (v, q) => int(v, q, 1))),
    wavesError: bool(o.wavesError, `${path}.wavesError`),
    progress: {
      ...(p.backlog === undefined ? {} : { backlog: int(p.backlog, `${path}.progress.backlog`) }),
      todo: int(p.todo, `${path}.progress.todo`),
      doing: int(p.doing, `${path}.progress.doing`),
      done: int(p.done, `${path}.progress.done`),
      archived: int(p.archived, `${path}.progress.archived`),
      total: int(p.total, `${path}.progress.total`),
    },
    detailVersions: { document: str(v.document, `${path}.detailVersions.document`) },
  };
}

function parseProblem(value: unknown, path: string): SummaryProblem {
  const o = exact(value, path, ['file', 'field', 'reason']);
  return {
    file: str(o.file, `${path}.file`),
    field: str(o.field, `${path}.field`),
    reason: str(o.reason, `${path}.reason`),
  };
}

const MESSAGE_TYPES = ['question', 'request'] as const;
const PARTIES = ['ai', 'human'] as const;
const PLAN_STATES = ['planning', 'done', 'failed'] as const;
const PLAN_FAILURES = ['error', 'stopped', 'empty'] as const;

function parsePlan(value: unknown, path: string): MessagePlan {
  const o = exact(value, path, ['state', 'endedAt', 'cards', 'epicId', 'failure']);
  return {
    state: oneOf(o.state, `${path}.state`, PLAN_STATES),
    endedAt: nullableStr(o.endedAt, `${path}.endedAt`),
    cards: list(o.cards, `${path}.cards`, (v, q) => int(v, q, 1)),
    epicId: nullableStr(o.epicId, `${path}.epicId`),
    failure: o.failure === null ? null : oneOf(o.failure, `${path}.failure`, PLAN_FAILURES),
  };
}

function parseMessage(value: unknown, path: string): Message {
  const o = exact(
    value,
    path,
    ['id', 'type', 'from', 'to', 'turn', 'title', 'createdAt', 'tasks', 'epicId'],
    ['plan'],
  );
  return {
    id: str(o.id, `${path}.id`),
    type: oneOf(o.type, `${path}.type`, MESSAGE_TYPES),
    from: oneOf(o.from, `${path}.from`, PARTIES),
    to: oneOf(o.to, `${path}.to`, PARTIES),
    turn: o.turn === null ? null : oneOf(o.turn, `${path}.turn`, PARTIES),
    title: str(o.title, `${path}.title`),
    createdAt: str(o.createdAt, `${path}.createdAt`),
    tasks: list(o.tasks, `${path}.tasks`, (v, q) => int(v, q, 1)),
    epicId: nullableStr(o.epicId, `${path}.epicId`),
    ...(o.plan === undefined ? {} : { plan: parsePlan(o.plan, `${path}.plan`) }),
  };
}

function parseQuestion(value: unknown, path: string): SummaryQuestion {
  const o = exact(value, path, ['id', 'title', 'recommendedChoiceId', 'referencedBy', 'createdAt']);
  return {
    id: str(o.id, `${path}.id`),
    title: str(o.title, `${path}.title`),
    recommendedChoiceId: nullableStr(o.recommendedChoiceId, `${path}.recommendedChoiceId`),
    referencedBy: list(o.referencedBy, `${path}.referencedBy`, (v, q) => int(v, q, 1)),
    createdAt: str(o.createdAt, `${path}.createdAt`),
  };
}

/** The Summary response body, or a `ContractError`. */
export function parseSummary(value: unknown): Summary {
  const o = exact(
    value,
    'summary',
    ['project', 'version', 'tasks', 'epics', 'problems'],
    ['questions', 'messages'],
  );
  const project = exact(o.project, 'summary.project', ['id', 'name', 'versions', 'releaseVersion']);
  const summary: Summary = {
    project: {
      id: str(project.id, 'summary.project.id'),
      name: str(project.name, 'summary.project.name'),
      versions: list(project.versions, 'summary.project.versions', str),
      releaseVersion: nullableStr(project.releaseVersion, 'summary.project.releaseVersion'),
    },
    version: str(o.version, 'summary.version'),
    tasks: list(o.tasks, 'summary.tasks', parseTask),
    epics: list(o.epics, 'summary.epics', parseEpic),
    problems: list(o.problems, 'summary.problems', parseProblem),
  };
  if (o.questions !== undefined) {
    summary.questions = list(o.questions, 'summary.questions', parseQuestion);
  }
  if (o.messages !== undefined) {
    summary.messages = list(o.messages, 'summary.messages', parseMessage);
  }
  return summary;
}

function parseChange(value: unknown, path: string): Change {
  const o = exact(value, path, ['resource', 'id', 'facets']);
  const resource = oneOf(o.resource, `${path}.resource`, RESOURCES);
  const id = resource === 'task' ? int(o.id, `${path}.id`, 1) : str(o.id, `${path}.id`);
  const facets: Facet[] = list(o.facets, `${path}.facets`, (v, p) => oneOf(v, p, FACETS));
  if (facets.length === 0) fail(`${path}.facets`, 'at least one facet');
  if (new Set(facets).size !== facets.length) fail(`${path}.facets`, 'no repeated facet');
  if (resource === 'messages' && facets.some((f) => f !== 'summary')) {
    fail(`${path}.facets`, 'only summary for messages');
  }
  if (resource === 'project' && facets.some((f) => f !== 'summary' && f !== 'deleted')) {
    fail(`${path}.facets`, 'only summary or deleted for a project');
  }
  if (facets.includes('runState') && resource !== 'task') {
    fail(`${path}.facets`, 'runState only for a task');
  }
  if (facets.includes('request') && (resource !== 'task' || !facets.includes('summary'))) {
    fail(`${path}.facets`, 'request only for a task, with summary');
  }
  return { resource, id, facets };
}

/** The data of an SSE `changed` event (a JSON object or its text), or a `ContractError`. */
export function parseChanged(input: unknown): ChangedEvent {
  let value = input;
  if (typeof input === 'string') {
    try {
      value = JSON.parse(input);
    } catch {
      fail('changed', 'JSON');
    }
  }
  const o = exact(value, 'changed', ['instanceId', 'seq', 'projectId', 'changes']);
  return {
    instanceId: str(o.instanceId, 'changed.instanceId'),
    seq: int(o.seq, 'changed.seq'),
    projectId: str(o.projectId, 'changed.projectId'),
    changes: list(o.changes, 'changed.changes', parseChange),
  };
}
