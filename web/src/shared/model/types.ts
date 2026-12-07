export type ColumnName = 'backlog' | 'todo' | 'doing' | 'done';
export type RunState = 'idle' | 'running' | 'paused';

/** Why a card is in its run state; the codes are stable. */
export type RunReason =
  | 'not_run'
  | 'queued'
  | 'slot_wait'
  | 'workspace_wait'
  | 'awaiting_answer'
  | 'stopped_by_person'
  | 'retry_wait'
  | 'rate_limited'
  | 'auth_required'
  | 'failed'
  | 'ended_unmet'
  | 'denied'
  | 'stalled';

/**
 * The run state of a card the board runs, derived from the scheduler: the reason, what it names
 * (`detail`: the denied operation), when the state began, when a retry or a limit ends, and whether
 * a session may take the card up. `agentStatus` of the same card carries `state`.
 */
export interface RunStateInfo {
  state: RunState;
  reason: RunReason | null;
  detail?: string;
  since: string | null;
  retryAt: string | null;
  startable: boolean;
  source: 'stored' | 'scheduler';
}
export type Assignee = 'ai' | 'human';
/** Who still writes a card or epic: a person in the browser (an edit lock). */
export type Draft = 'human';

/** One option of a decision request. */
export interface Choice {
  id: string;
  label: string;
}

export interface HistoryEvent {
  at: string;
  reason: string;
  /** Set to `orchestrator` when an approved orchestrator wrote the entry. */
  by?: 'orchestrator';
}

export interface Attachment {
  id: string;
  name: string;
  mediaType: string;
  size: number;
  createdAt: string;
}

/** A result an agent delivered to the requester: a summary, optionally an image and a link. */
export interface TaskResult {
  /** Counts up from 1 within the task; never changes or repeats. */
  version: number;
  key: string;
  kind: 'progress' | 'final';
  /** The heading: the title the agent gave, or the first sentence of the summary (at most 80 characters). */
  title: string;
  summary: string;
  /** The ID of the image of a result that has exactly one; see `resultImageIds`. */
  attachmentId?: string;
  /** The IDs of the images of a result that has several, in order. */
  attachmentIds?: string[];
  /** A URL or storage location of the main artifact; shown as text, never opened by the board. */
  link?: string;
  /** The result plan (`RP-<n>`) this result delivers; absent for a result with no plan. */
  planId?: string;
  at: string;
}

/** One planned result of a task: what will be delivered and in which state it should be. */
export interface ResultPlan {
  /** `RP-<n>`; the server assigns it when a new plan is saved without one. */
  id: string;
  /** What will be delivered. */
  content: string;
  /** In words, the state in which it should be delivered. */
  condition: string;
  /** The final result; at most one plan of a task is final. */
  final?: boolean;
}

/** A plan with whether it has been delivered: the version of the first result that delivers it. */
export interface ResultPlanView extends ResultPlan {
  deliveredResultVersion: number | null;
}

/** Every image of a result in order, whichever field holds them (older data has only `attachmentId`). */
export function resultImageIds(result: TaskResult): string[] {
  if (result.attachmentIds !== undefined && result.attachmentIds.length > 0)
    return result.attachmentIds;
  return result.attachmentId !== undefined ? [result.attachmentId] : [];
}

/** The epic a card belongs to, as the board shows it. */
export interface EpicRef {
  id: string;
  name: string;
  /** `#RRGGBB`. */
  color: string;
}

export interface Epic extends EpicRef {
  draft: Draft | null;
  /** The whole EPIC.md text, frontmatter included. */
  document: string;
  /** EPIC.md without its frontmatter. The whole file when the frontmatter has a defect. */
  body: string;
  /** The task order of the epic as waves (EPIC.md `waves`); empty when none is stored. */
  waves: number[][];
  /** The stored order cannot be read; it is then ignored. */
  wavesError: boolean;
  attachments: Attachment[];
  createdAt: string;
  updatedAt: string;
}

/** The immutable identifier of a project: 32 lowercase hexadecimal digits. */
export type ProjectId = string;

export interface Project {
  id: ProjectId;
  name: string;
  createdAt: string;
  /** The versions the project lists. Only the sample-data server sets it; the real server sends them in the Summary. */
  versions?: string[];
  /** The version new work is planned for. Only the sample-data server sets it. */
  releaseVersion?: string | null;
}

/** A format defect in a shared file. `file` is relative to the shared folder. */
export interface Problem {
  file: string;
  field: string;
  reason: string;
}

/** One completion condition, read from the frontmatter of a TASK.md. */
export interface AcceptanceItem {
  id: string;
  text: string;
  done: boolean;
}

/** How many completion conditions a card has and how many are done. */
export interface AcceptanceCounts {
  done: number;
  total: number;
}

/**
 * A task as a list shows it: no body, condition text, history or files. A full `Task` is also a
 * `TaskSummary`, so a screen that needs only this part takes either.
 */
export interface AssignedAgent {
  id: string;
  name: string;
}

export interface TaskSummary {
  id: number;
  title: string;
  assignee: Assignee;
  assignedAgent?: AssignedAgent;
  taskStatus: ColumnName;
  /** Time of the last real lane change; independent of later notes and edits. */
  taskStatusChangedAt: string;
  position: number;
  agentStatus: RunState;
  /** Why the card is in its run state; absent for a card without a run. */
  runState?: RunStateInfo;
  /** The task refers to an open question; shown over the run state. Derived, never stored. */
  awaitingAnswer: boolean;
  agentStatusChangedAt: string;
  pendingReason: string | null;
  pendingRequestId: string | null;
  pendingChoices: Choice[];
  /** The open questions the card waits on; a card read from an older source leaves it out. */
  openQuestionIds?: string[];
  epic: EpicRef | null;
  updatedAt: string;
  /** When the task was created; a card built from the Summary carries it. */
  createdAt?: string;
  /** A draft is read-only for agents until a person finalizes it. */
  draft: Draft | null;
  /** A direct TASK.md edit is awaiting a person's confirmation. */
  externalEdit?: boolean;
  /** The conditions themselves, or only their counts where the text is not loaded. */
  acceptance: AcceptanceItem[] | AcceptanceCounts;
  /** The conditions cannot be read from the frontmatter. */
  acceptanceError?: boolean;
  /** The version the card is planned for; `null` or absent when unplanned. */
  plannedVersion?: string | null;
  /**
   * The unfinished card of the epic's order that keeps this Todo card from running yet; absent
   * when nothing does. The server judges it and sends it in the Summary; never stored.
   */
  waitingFor?: number;
  /**
   * A person may take the card back to the Backlog: a Todo card nobody has started. The server
   * judges it and sends it in the Summary; a card without it offers no way back.
   */
  canReturnToBacklog?: boolean;
}

export interface Task {
  id: number;
  title: string;
  /** The whole TASK.md text, frontmatter included. */
  description: string;
  /** TASK.md without its frontmatter. The whole file when the frontmatter has a defect. */
  body: string;
  acceptance: AcceptanceItem[];
  acceptanceError: boolean;
  /** The version the task is planned for; `null` or absent when unplanned. */
  plannedVersion?: string | null;
  assignee: Assignee;
  assignedAgent?: AssignedAgent;
  taskStatus: ColumnName;
  /** Time of the last real lane change; independent of later notes and edits. */
  taskStatusChangedAt: string;
  position: number;
  agentStatus: RunState;
  /** See `TaskSummary.runState`. */
  runState?: RunStateInfo;
  /** The task refers to an open question; shown over the run state. Derived, never stored. */
  awaitingAnswer: boolean;
  pendingReason: string | null;
  pendingRequestId: string | null;
  pendingChoices: Choice[];
  /** The open questions the card waits on; a card read from an older source leaves it out. */
  openQuestionIds?: string[];
  epic: EpicRef | null;
  createdAt: string;
  updatedAt: string;
  agentStatusChangedAt: string;
  /** A draft is read-only for agents until a person finalizes it. */
  draft: Draft | null;
  archivedAt?: string | null;
  /** TASK.md frontmatter history, read from the canonical Markdown file. */
  history: HistoryEvent[];
  attachments: Attachment[];
  /** See `TaskSummary.waitingFor`. */
  waitingFor?: number;
}

/** Response body of `GET /api/projects`. */
export interface ProjectList {
  projects: Project[];
  catalogVersion: string;
}

/** How many of an epic's tasks are in each group. `total` is the sum of the four. */
export interface EpicTaskCounts {
  /** Plans that are not started: the Backlog. Left out when 0, as the server does. */
  backlog?: number;
  todo: number;
  doing: number;
  done: number;
  archived: number;
  total: number;
}

/**
 * A whole project in one value. The server no longer answers with it (the client reads the Summary and
 * the Detail instead); it remains as the shape of the sample data and the test fixtures, which
 * `app/development/boardWire.ts` splits into a Summary and Details.
 */
export interface Board {
  project: Project;
  version: string;
  cursor: string;
  epics: Epic[];
  /** The counts of every epic, keyed by epic ID, from the same snapshot as `epics`. */
  epicTaskCounts: Record<string, EpicTaskCounts>;
  tasks: Task[];
  problems: Problem[];
}

/** What a card dialog (ask, edit, epic) is asked to do. */
export type DialogAction =
  | { kind: 'request' }
  | { kind: 'edit'; task: Task; archived?: boolean }
  | { kind: 'epic'; epic: Epic };

/** Error body shared by the CLI `--json` output and the Web API. */
export interface ApiError {
  error: {
    code: string;
    message: string;
    reason: string;
  };
}
