export type RuntimeWorkKind = 'epic' | 'task';

export type RuntimeBoardLane = 'backlog' | 'todo' | 'doing' | 'done' | 'canceled';

export type RuntimeWorkPhase =
  | 'requested'
  | 'planning'
  | 'awaiting_approval'
  | 'ready'
  | 'executing'
  | 'revising'
  | 'verifying'
  | 'completed'
  | 'canceled';

export interface RuntimeWorkItem {
  id: number;
  project_id: string;
  workspace: string;
  kind: RuntimeWorkKind;
  parent_epic_id: number | null;
  title: string;
  rank: number;
  lane: RuntimeBoardLane;
  phase: RuntimeWorkPhase;
  version: number;
  current_revision_id: number | null;
  current_contract_id: number | null;
}

export interface RuntimeChangeRequest {
  id: number;
  work_id: number;
  body: string;
  state: 'pending' | 'absorbed' | 'replanned' | 'rejected';
  received_at: number;
  resolution_reason: string | null;
  resolved_revision_id: number | null;
}

export interface RuntimeResultLink {
  label: string;
  url: string;
}

export interface RuntimeResult {
  id: number;
  work_id: number;
  contract_id: number;
  revision_id: number | null;
  stage: 'interim' | 'final';
  title: string;
  summary: string;
  links: RuntimeResultLink[];
  document_hash: string | null;
  media_type: string | null;
  created_at: number;
}

export interface RuntimeEvidence {
  id: number;
  work_id: number;
  contract_id: number;
  kind: 'verification' | 'final_result';
  summary: string;
  document_hash: string | null;
  recorded_at: number;
}

export interface RuntimeCompletionCheck {
  ready: boolean;
  blockers: unknown[];
}

export interface RuntimeSummaryItem {
  work: RuntimeWorkItem;
  waiting_reason: string | null;
  retry_at: number | null;
  pending_change_requests: RuntimeChangeRequest[];
  results: RuntimeResult[];
  completion: RuntimeCompletionCheck;
}

export interface RuntimeSummary {
  sleeping: boolean;
  items: RuntimeSummaryItem[];
}

export interface RuntimeWorkResults {
  results: RuntimeResult[];
  evidence: RuntimeEvidence[];
}

export interface RuntimeWakeupReport {
  sleep_started_at: number | null;
  sleep_ended_at: number;
  delegated_decisions: unknown[];
  unanswered_questions: unknown[];
  recorded_evidence: RuntimeEvidence[];
}

export interface RuntimeEvent {
  kind: string;
  work_id: number | null;
  version: number | null;
}
