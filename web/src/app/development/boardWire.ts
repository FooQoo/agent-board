import type { Board, Epic, EpicTaskCounts, Task } from '../../shared/api/contracts.ts';
import { waitingForByTask } from './waitingFor.ts';
import type {
  DetailEvent,
  DetailSection,
  Summary,
  SummaryQuestion,
} from '../../shared/data/api/contracts.ts';

/**
 * Sample-data and test helpers: the Summary and the Detail streams a server would write for a
 * board snapshot. Only the sample-data server and the tests import this module;
 * the production build does not.
 */

function digest(value: unknown): string {
  const text = JSON.stringify(value);
  let hash = 5381;
  for (let i = 0; i < text.length; i++) hash = ((hash * 33) ^ text.charCodeAt(i)) >>> 0;
  return hash.toString(16).padStart(8, '0');
}

const documentVersion = (task: Pick<Task, 'body' | 'acceptance' | 'attachments'>) =>
  digest({ body: task.body, acceptance: task.acceptance, attachments: task.attachments });
const historyVersion = (task: Pick<Task, 'history'>) => digest(task.history);
const epicVersion = (epic: Pick<Epic, 'body' | 'attachments'>) =>
  digest({ body: epic.body, attachments: epic.attachments });

/**
 * The sample data has no question files: a card's decision request stands for one open question,
 * with the request's ID and the first line of its reason as the title.
 */
export function questionOf(task: Task): SummaryQuestion | null {
  if (!task.awaitingAnswer || !task.pendingRequestId || task.archivedAt) return null;
  return {
    id: task.pendingRequestId,
    title: (task.pendingReason ?? '').split('\n')[0]?.slice(0, 200) ?? '',
    recommendedChoiceId: null,
    referencedBy: [task.id],
    createdAt: task.agentStatusChangedAt,
  };
}

export function summaryOfBoard(board: Board): Summary {
  const waiting = waitingForByTask(board.tasks, board.epics);
  const summary: Summary = {
    project: {
      id: board.project.id,
      name: board.project.name,
      versions: board.project.versions ?? [],
      releaseVersion: board.project.releaseVersion ?? null,
    },
    version: '',
    tasks: board.tasks.map((task) => {
      const entry: Summary['tasks'][number] = {
        id: task.id,
        title: task.title,
        taskStatus: task.taskStatus,
        agentStatus: task.agentStatus,
        awaitingAnswer: task.awaitingAnswer,
        assignee: task.assignee,
        draft: task.draft,
        position: task.position,
        epicId: task.epic?.id ?? null,
        acceptance: {
          done: task.acceptance.filter((item) => item.done).length,
          total: task.acceptance.length,
        },
        acceptanceError: task.acceptanceError,
        plannedVersion: task.plannedVersion ?? null,
        createdAt: task.createdAt,
        updatedAt: task.updatedAt,
        pendingRequestId: task.pendingRequestId,
        pendingReason: task.pendingReason,
        pendingChoices: task.pendingChoices,
        // The sample data keeps no results: an Idle Todo card has not been started.
        canReturnToBacklog: task.taskStatus === 'todo' && task.agentStatus === 'idle',
        taskStatusChangedAt: task.taskStatusChangedAt,
        agentStatusChangedAt: task.agentStatusChangedAt,
        detailVersions: { document: documentVersion(task), history: historyVersion(task) },
      };
      const blocker = waiting.get(task.id);
      if (blocker !== undefined) entry.waitingFor = blocker;
      const asked = questionOf(task);
      if (asked) {
        entry.questionIds = [asked.id];
        entry.openQuestionIds = [asked.id];
      }
      return entry;
    }),
    questions: board.tasks.flatMap((task) => {
      const asked = questionOf(task);
      return asked ? [asked] : [];
    }),
    // Each open question is one message waiting on the person.
    messages: board.tasks.flatMap((task) => {
      const asked = questionOf(task);
      return asked
        ? [
            {
              id: asked.id,
              type: 'question' as const,
              from: 'ai' as const,
              to: 'human' as const,
              turn: 'human' as const,
              title: asked.title,
              createdAt: asked.createdAt,
              tasks: asked.referencedBy,
              epicId: task.epic?.id ?? null,
            },
          ]
        : [];
    }),
    epics: board.epics.map((epic) => ({
      id: epic.id,
      name: epic.name,
      color: epic.color,
      draft: epic.draft,
      waves: epic.waves,
      wavesError: epic.wavesError,
      progress: progressOf(board.epicTaskCounts[epic.id]),
      detailVersions: { document: epicVersion(epic) },
    })),
    problems: board.problems,
  };
  summary.version = digest(summary);
  return summary;
}

/** The sections a Detail request names, in the contract's order. */
export function requestedSections(
  query: string | null,
  fallback: DetailSection[],
): DetailSection[] {
  const named = new URLSearchParams(query ?? '').get('sections');
  if (named === null) return fallback;
  const wanted = named.split(',');
  return (['document', 'history'] as const).filter((section) => wanted.includes(section));
}

export function taskDetailEvents(
  projectId: string,
  task: Task,
  sections: DetailSection[],
): DetailEvent[] {
  const versions = {
    ...(sections.includes('document') ? { document: documentVersion(task) } : {}),
    ...(sections.includes('history') ? { history: historyVersion(task) } : {}),
  };
  const events: DetailEvent[] = [
    { type: 'start', resource: 'task', id: task.id, projectId, sections, versions },
  ];
  if (sections.includes('document')) {
    events.push({ type: 'section-start', section: 'document' });
    events.push({ type: 'attachments', items: task.attachments ?? [] });
    if (task.body !== '') events.push({ type: 'block', kind: 'markdown', text: task.body });
    for (const item of task.acceptance) events.push({ type: 'acceptance', ...item });
    events.push({
      type: 'section-end',
      section: 'document',
      count: (task.body !== '' ? 1 : 0) + task.acceptance.length,
    });
  }
  if (sections.includes('history')) {
    events.push({ type: 'section-start', section: 'history' });
    for (const item of task.history) events.push({ type: 'history-item', ...item });
    events.push({ type: 'section-end', section: 'history', count: task.history.length });
  }
  events.push({ type: 'complete', versions });
  return events;
}

export function epicDetailEvents(projectId: string, epic: Epic): DetailEvent[] {
  const versions = { document: epicVersion(epic) };
  const blocks: DetailEvent[] =
    epic.body !== '' ? [{ type: 'block', kind: 'markdown', text: epic.body }] : [];
  return [
    { type: 'start', resource: 'epic', id: epic.id, projectId, sections: ['document'], versions },
    { type: 'section-start', section: 'document' },
    { type: 'attachments', items: epic.attachments ?? [] },
    ...blocks,
    { type: 'section-end', section: 'document', count: blocks.length },
    { type: 'complete', versions },
  ];
}

export const ndjson = (events: DetailEvent[]): string =>
  `${events.map((event) => JSON.stringify(event)).join('\n')}\n`;

/** The counts as the server writes them: `backlog` is left out when it is 0. */
function progressOf(counts: EpicTaskCounts | undefined) {
  const { backlog, ...rest } = counts ?? { todo: 0, doing: 0, done: 0, archived: 0, total: 0 };
  return backlog ? { backlog, ...rest } : rest;
}
