import type { EpicRef, TaskSummary } from '../../api/contracts';
import type { SummaryEpic, SummaryTask } from './contracts';

/** An epic that the Summary does not list is still shown by its ID, in a neutral color. */
const UNLISTED_EPIC_COLOR = 'var(--epic-unlisted)';

/**
 * A card from the Summary's task, the one conversion the PC board and the phone share. The epic is
 * resolved against the Summary's epics. What the server judges (the card a Todo card waits for,
 * and whether it can go back to the Backlog) is taken as it is.
 */
export function toTaskSummary(task: SummaryTask, epics: readonly SummaryEpic[]): TaskSummary {
  const listed = task.epicId === null ? undefined : epics.find((item) => item.id === task.epicId);
  const epic: EpicRef | null =
    task.epicId === null
      ? null
      : listed
        ? { id: listed.id, name: listed.name, color: listed.color }
        : { id: task.epicId, name: task.epicId, color: UNLISTED_EPIC_COLOR };
  const card: TaskSummary = {
    id: task.id,
    title: task.title,
    assignee: task.assignee,
    assignedAgent: task.assignedAgent,
    taskStatus: task.taskStatus,
    taskStatusChangedAt: task.taskStatusChangedAt,
    position: task.position,
    agentStatus: task.agentStatus,
    runState: task.runState,
    awaitingAnswer: task.awaitingAnswer,
    agentStatusChangedAt: task.agentStatusChangedAt,
    pendingReason: task.pendingReason,
    pendingRequestId: task.pendingRequestId,
    pendingChoices: task.pendingChoices,
    openQuestionIds: task.openQuestionIds ?? [],
    epic,
    updatedAt: task.updatedAt,
    createdAt: task.createdAt,
    draft: task.draft,
    externalEdit: task.externalEdit,
    acceptance: { done: task.acceptance.done, total: task.acceptance.total },
    acceptanceError: task.acceptanceError,
    plannedVersion: task.plannedVersion,
    canReturnToBacklog: task.canReturnToBacklog,
  };
  if (task.waitingFor !== undefined) card.waitingFor = task.waitingFor;
  return card;
}
