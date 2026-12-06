// The wire contract of the data layer, mirrored from `src/server/contracts/` in the Rust server.
// The shapes are checked against the golden examples in `tests/fixtures/data-layer/`.
// This file has types only; parsing is in `parse.ts` and the Detail order checks in
// `detail-stream.ts`.
import type {
  AssignedAgent,
  Assignee,
  Attachment,
  Choice,
  ColumnName,
  Draft,
  ProjectId,
  RunState,
  RunStateInfo,
} from '../../api/contracts';

/** An opaque content hash. Compare for equality; never read it. */
export type Version = string;

export type DetailSection = 'document' | 'history';

// ---- Summary: `GET .../projects/{projectId}/summary`

export interface SummaryProject {
  id: ProjectId;
  name: string;
  /** The versions the project lists, in the order they were added. */
  versions: string[];
  /** The version new work is planned for; `null` when none is set. */
  releaseVersion: string | null;
}

export interface AcceptanceCount {
  done: number;
  total: number;
}

export interface TaskDetailVersions {
  document: Version;
  history: Version;
}

/** A task without its body, acceptance text and history. */
export interface SummaryTask {
  id: number;
  title: string;
  taskStatus: ColumnName;
  agentStatus: RunState;
  /** Why the card is in its run state; absent for a card without a run. */
  runState?: RunStateInfo;
  /** The task refers to an open question (or its questions cannot be read). */
  awaitingAnswer: boolean;
  assignee: Assignee;
  assignedAgent?: AssignedAgent;
  draft: Draft | null;
  externalEdit?: boolean;
  position: number;
  epicId: string | null;
  acceptance: AcceptanceCount;
  /** The conditions cannot be read from the frontmatter; the full text is then the body. */
  acceptanceError: boolean;
  /** The version the task is planned for; `null` when unplanned. */
  plannedVersion: string | null;
  /** When the task was created. */
  createdAt: string;
  updatedAt: string;
  pendingRequestId: string | null;
  pendingReason: string | null;
  pendingChoices: Choice[];
  /** The questions the task refers to, and those of them still open. */
  questionIds?: string[];
  openQuestionIds?: string[];
  /**
   * For a Todo card of an ordered epic, the first unfinished card of the waves before its own,
   * which keeps it from running yet; absent when nothing does. The server judges it.
   */
  waitingFor?: number;
  /** A person may take the card back to the Backlog: a Todo card nobody has started. */
  canReturnToBacklog: boolean;
  taskStatusChangedAt: string;
  agentStatusChangedAt: string;
  /** Written by older versions for the guide's sample cards; the app no longer reads it. */
  onboardingSample?: { runId: string; ordinal: number };
  detailVersions: TaskDetailVersions;
}

export interface SummaryEpicProgress {
  /** Plans in the Backlog; the server leaves it out when 0. */
  backlog?: number;
  todo: number;
  doing: number;
  done: number;
  archived: number;
  total: number;
}

export interface SummaryEpic {
  id: string;
  name: string;
  /** `#RRGGBB`. */
  color: string;
  draft: Draft | null;
  /** The epic's task order as waves of task IDs; empty when it sets none. The tasks of a wave can run in parallel. */
  waves: number[][];
  /** The stored order cannot be read, so it is ignored. */
  wavesError: boolean;
  progress: SummaryEpicProgress;
  detailVersions: { document: Version };
}

export interface SummaryProblem {
  file: string;
  field: string;
  reason: string;
}

/** An open question of the project; the full text is read with `GET .../messages/{questionId}`. */
export interface SummaryQuestion {
  id: string;
  /** The first line of the question, up to 200 characters. */
  title: string;
  recommendedChoiceId: string | null;
  /** The unarchived tasks that wait on the question. */
  referencedBy: number[];
  createdAt: string;
}

export type MessageType = 'question' | 'request';
export type MessageParty = 'ai' | 'human';

/**
 * How the planning of a request that names no card stands. `awaiting`: the session ended without
 * a card and left a question it asked for the request unanswered; answering it resumes the plan.
 */
export type MessagePlanState = 'planning' | 'awaiting' | 'done' | 'failed';
/** Why a plan made no card: the session failed, a person stopped it, or it made none. */
export type MessagePlanFailure = 'error' | 'stopped' | 'empty';

/** The planning of a request that names no card: it stays listed while a session plans it, and after. */
export interface MessagePlan {
  state: MessagePlanState;
  /** When the planning session ended; null while it plans. */
  endedAt: string | null;
  /** The cards the plan made. */
  cards: number[];
  /** The epic the plan made, when it made one. */
  epicId: string | null;
  failure: MessagePlanFailure | null;
  /** The planning started a run, whose log can be opened. */
  hasRun?: boolean;
  /** Why the planning run stopped, as the run state's reason code; null while it has not. */
  reason?: string | null;
  /** The questions the planning session asked for the request, read with the opened request. */
  questions?: MessagePlanQuestion[];
}

/** A question a planning session asked for its request. */
export interface MessagePlanQuestion {
  id: string;
  status: 'open' | 'answered' | 'withdrawn' | 'held';
}

/**
 * A question or a request in one shape. `turn` is who has to act (`null`: over; the server lists
 * open items only). The `id` is `Q-<n>`.
 */
export interface Message {
  id: string;
  type: MessageType;
  from: MessageParty;
  to: MessageParty;
  turn: MessageParty | null;
  /** The first line of a message. */
  title: string;
  createdAt: string;
  tasks: number[];
  epicId: string | null;
  /** For a question a planning session asked: the ID of the request it was asked for. */
  requestId?: string;
  /** The planning of a request with no card; absent for every other message. */
  plan?: MessagePlan;
  /** A question that needs no answer: the work goes on. Absent for everything else. */
  notice?: boolean;
}

export interface Summary {
  project: SummaryProject;
  version: Version;
  tasks: SummaryTask[];
  epics: SummaryEpic[];
  problems: SummaryProblem[];
  /** The open questions, in ID order. */
  questions?: SummaryQuestion[];
  /** Open questions and requests, oldest first; a mock may leave it out. */
  messages?: Message[];
}

// ---- Detail NDJSON: `.../tasks/{id}/detail`, `.../epics/{epicId}/detail`

export type DetailResource = 'task' | 'epic';
export type BlockKind = 'markdown' | 'mermaid';

/** The versions of the sections in one stream; `start` and `complete` carry the same value. */
export interface DetailVersions {
  document?: Version;
  history?: Version;
}

export interface DetailImage {
  /** The same string as the URL in the block's text. */
  src: string;
  /** Absent when the file header cannot be read. */
  width?: number;
  height?: number;
}

/** One attachment of a task or an epic, as its record in `task.json` / `epic.json` has it. */
export type DetailAttachment = Attachment;

/** The payload of the `run` event of a task's Detail stream. */
export interface DetailRunWire {
  hasTool: boolean;
  run: Record<string, unknown>;
  epicRun?: Record<string, unknown>;
}

export type DetailEvent =
  | {
      type: 'start';
      resource: DetailResource;
      id: number | string;
      projectId: ProjectId;
      sections: DetailSection[];
      versions: DetailVersions;
    }
  | { type: 'section-start'; section: DetailSection }
  /** The attachments of the resource: once per `document` section, before the first block. */
  | { type: 'attachments'; items: DetailAttachment[] }
  /**
   * What a task's run button needs, once per `document` section of a task that can run: after
   * `attachments`, before the first block. `run` and `epicRun` are the answers of the card's and
   * its epic's run routes; `epicRun` is absent for a card outside an epic.
   */
  | {
      type: 'run';
      hasTool: boolean;
      run: Record<string, unknown>;
      epicRun?: Record<string, unknown>;
    }
  | { type: 'block'; kind: BlockKind; text: string; images?: DetailImage[] }
  | { type: 'acceptance'; id: string; text: string; done: boolean }
  | { type: 'history-item'; at: string; reason: string; by?: 'orchestrator' }
  | { type: 'section-end'; section: DetailSection; count: number }
  | { type: 'complete'; versions: DetailVersions };

// ---- SSE `changed`

/** `messages`: the project's questions or requests changed; its ID is the project's and its only facet `summary`. */
export type ChangeResource = 'task' | 'epic' | 'project' | 'messages';
/**
 * `request`: a task's pending decision request was asked, answered, or withdrawn. It always comes
 * with `summary` and is applied even while a panel holds the other updates back. `runState`: the
 * card's derived run state changed; only a task has it, and it asks for the Summary like `summary`.
 */
export type Facet = 'summary' | 'request' | 'document' | 'history' | 'deleted' | 'runState';

export interface Change {
  resource: ChangeResource;
  /** An integer for a task, a string for an epic and a project. */
  id: number | string;
  facets: Facet[];
}

export interface ChangedEvent {
  /** Identifies one server start; a new value means `seq` began again. */
  instanceId: string;
  /** Grows by one per `changed` within an instance; a gap means a missed event. */
  seq: number;
  projectId: ProjectId;
  changes: Change[];
}
