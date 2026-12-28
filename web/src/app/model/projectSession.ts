import type { DialogAction, ProjectId } from '../../shared/model/types';
import type { OperationKind } from '../../shared/model/operations';
import type { ViewMode } from '../../shared/ui/app-header/Header';

/** A form or confirmation that must finish or be cancelled before the project can change. */
export interface Operation {
  id: number;
  kind: OperationKind;
  /** The project the operation started in. Writes always go here. */
  projectId: ProjectId;
  saving: boolean;
}

/** The latest project requested through the URL while an operation was open. `null` means no project. */
export interface PendingTarget {
  projectId: ProjectId | null;
}

export interface SessionState {
  /** The project whose board is shown. The URL holds the requested one. */
  activeProjectId: ProjectId | null;
  selectedId: number | null;
  viewMode: ViewMode;
  archiveSelectedId: number | null;
  /** The epic whose details the epic list shows, by epic ID. */
  epicSelectedId: string | null;
  dialog: DialogAction | null;
  operation: Operation | null;
  pendingTarget: PendingTarget | null;
}

export type SessionAction =
  | { type: 'URL_REQUESTED'; projectId: ProjectId | null }
  | { type: 'SELECT_CARD'; id: number | null }
  | { type: 'SET_VIEW_MODE'; mode: ViewMode }
  | { type: 'SELECT_ARCHIVE_CARD'; id: number | null }
  | { type: 'SELECT_EPIC'; id: string | null }
  | {
      type: 'OPEN_OPERATION';
      operationId: number;
      kind: OperationKind;
      projectId: ProjectId;
      dialog?: DialogAction;
    }
  | { type: 'SAVE_STARTED'; operationId: number }
  | { type: 'SAVE_FAILED'; operationId: number }
  | { type: 'OPERATION_FINISHED'; operationId: number }
  | { type: 'OPERATION_CANCELLED'; operationId: number }
  | { type: 'CARD_REMOVED'; operationId: number; projectId: ProjectId; taskId: number };

export function initSession(
  activeProjectId: ProjectId | null,
  selectedId: number | null = null,
): SessionState {
  return {
    activeProjectId,
    selectedId,
    viewMode: 'board',
    archiveSelectedId: null,
    epicSelectedId: null,
    dialog: null,
    operation: null,
    pendingTarget: null,
  };
}

/** Applies a project change: the selection and the dialog belong to the project that was shown. */
function applyProject(state: SessionState, projectId: ProjectId | null): SessionState {
  if (projectId === state.activeProjectId) {
    return state.pendingTarget === null ? state : { ...state, pendingTarget: null };
  }
  return {
    ...state,
    activeProjectId: projectId,
    // Nothing was shown before the first project, so a preset selection stays.
    selectedId: state.activeProjectId === null ? state.selectedId : null,
    viewMode: 'board',
    archiveSelectedId: null,
    epicSelectedId: null,
    dialog: null,
    pendingTarget: null,
  };
}

/** Ends the operation and applies the latest request that arrived while it was open. */
function finishOperation(state: SessionState): SessionState {
  const ended: SessionState = { ...state, operation: null, dialog: null };
  return state.pendingTarget ? applyProject(ended, state.pendingTarget.projectId) : ended;
}

export function sessionReducer(state: SessionState, action: SessionAction): SessionState {
  switch (action.type) {
    case 'URL_REQUESTED':
      if (state.operation === null) return applyProject(state, action.projectId);
      return {
        ...state,
        pendingTarget:
          action.projectId === state.activeProjectId ? null : { projectId: action.projectId },
      };
    case 'SELECT_CARD':
      return { ...state, selectedId: action.id };
    case 'SET_VIEW_MODE':
      if (state.operation !== null && state.viewMode !== action.mode) return state;
      return {
        ...state,
        viewMode: action.mode,
        selectedId: action.mode === 'board' ? state.selectedId : null,
        archiveSelectedId: action.mode === 'archive' ? state.archiveSelectedId : null,
        epicSelectedId: action.mode === 'epics' ? state.epicSelectedId : null,
      };
    case 'SELECT_ARCHIVE_CARD':
      if (state.operation !== null) return state;
      return { ...state, archiveSelectedId: action.id };
    case 'SELECT_EPIC':
      if (state.operation !== null) return state;
      return { ...state, epicSelectedId: action.id };
    case 'OPEN_OPERATION':
      if (state.operation !== null) return state;
      return {
        ...state,
        operation: {
          id: action.operationId,
          kind: action.kind,
          projectId: action.projectId,
          saving: false,
        },
        dialog: action.dialog ?? null,
      };
    case 'SAVE_STARTED':
    case 'SAVE_FAILED':
      if (state.operation?.id !== action.operationId) return state;
      return {
        ...state,
        operation: { ...state.operation, saving: action.type === 'SAVE_STARTED' },
      };
    case 'OPERATION_FINISHED':
    case 'OPERATION_CANCELLED':
      if (state.operation?.id !== action.operationId) return state;
      return finishOperation(state);
    case 'CARD_REMOVED': {
      const cleared: SessionState =
        state.activeProjectId === action.projectId && state.selectedId === action.taskId
          ? { ...state, selectedId: null }
          : state;
      const archiveCleared =
        cleared.activeProjectId === action.projectId && cleared.archiveSelectedId === action.taskId
          ? { ...cleared, archiveSelectedId: null }
          : cleared;
      return archiveCleared.operation?.id === action.operationId
        ? finishOperation(archiveCleared)
        : archiveCleared;
    }
  }
}

/** A project ID is 32 lowercase hexadecimal digits; anything else is an invalid URL value. */
export function isProjectId(value: string | null): value is ProjectId {
  return value !== null && /^[0-9a-f]{32}$/.test(value);
}
