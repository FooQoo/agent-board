import type { MessagePlan, MessagePlanQuestion } from '@/shared/data/api/contracts';

/** The planning run of a request that asked to go on to implementation, as the detail shows it. */
export interface RequestPlan {
  /** The planning session: `running` until it ends. */
  state: 'running' | 'ended';
  /** The cards the planning session made. */
  cards: number[];
  /** Why the board started no card (for example a plan of several cards); null when it started one or has not decided. */
  followUp: string | null;
  /** The run of the card the board started; null until it did. */
  implementation: {
    taskId: number;
    state: 'queued' | 'running' | 'ended';
    exitCode: number | null;
  } | null;
}

const record = (value: unknown): Record<string, unknown> | null =>
  typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : null;

/** Reads the `plan` of `GET …/messages/{id}`; null for a request that did not go on to implementation. */
export function parseRequestPlan(value: unknown): RequestPlan | null {
  const plan = record(value);
  if (!plan || plan.implement !== true) return null;
  const tasks = record(plan.created)?.tasks;
  const cards = Array.isArray(tasks)
    ? tasks.flatMap((task) => {
        const id = record(task)?.id;
        return typeof id === 'number' ? [id] : [];
      })
    : [];
  const run = record(plan.implementation);
  const state = run?.state;
  return {
    state: plan.state === 'ended' ? 'ended' : 'running',
    cards,
    followUp: typeof plan.followUp === 'string' && plan.followUp !== '' ? plan.followUp : null,
    implementation:
      run &&
      typeof run.taskId === 'number' &&
      (state === 'queued' || state === 'running' || state === 'ended')
        ? {
            taskId: run.taskId,
            state,
            exitCode: typeof run.exitCode === 'number' ? run.exitCode : null,
          }
        : null,
  };
}

const QUESTION_STATUSES = ['open', 'answered', 'withdrawn', 'held'] as const;

function questionsOf(values: unknown): MessagePlanQuestion[] {
  if (!Array.isArray(values)) return [];
  return values.flatMap((value) => {
    const item = record(value);
    const status = QUESTION_STATUSES.find((known) => known === item?.status);
    return typeof item?.id === 'string' && status ? [{ id: item.id, status }] : [];
  });
}

/**
 * Reads the `plan` of the request itself (what the planning of a request with no card made); null
 * when it has none. `run` is the `plan` of the detail, the planning run: it tells that a log can be
 * opened, why the run stopped, and the questions the session asked for the request.
 */
export function planningOf(value: unknown, run?: unknown): MessagePlan | null {
  const plan = record(value);
  if (!plan) return null;
  const { state, failure } = plan;
  if (state !== 'planning' && state !== 'awaiting' && state !== 'done' && state !== 'failed')
    return null;
  return {
    state,
    endedAt: typeof plan.endedAt === 'string' ? plan.endedAt : null,
    cards: Array.isArray(plan.cards)
      ? plan.cards.filter((id): id is number => typeof id === 'number')
      : [],
    epicId: typeof plan.epicId === 'string' ? plan.epicId : null,
    failure: failure === 'error' || failure === 'stopped' || failure === 'empty' ? failure : null,
    ...(record(run) && {
      hasRun: true,
      questions: questionsOf(record(run)?.questions),
      reason: typeof record(run)?.reason === 'string' ? (record(run)?.reason as string) : null,
    }),
  };
}
