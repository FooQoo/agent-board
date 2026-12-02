import type { TaskSummary, Epic } from '../../../shared/api/contracts';
import type { ProgressTaskRenderer } from './progressTypes';
import type { RunLogRenderer } from '../run/EpicRunPanel';
import { EpicEditorView } from './EpicEditorView';
import { useEpicEditor } from './useEpicEditor';
import type { EpicApi } from './epicApi';
import type { ChangeSubscription } from '../../../shared/ui/editor/useFollowLatest';
import type { RenderPlanField } from '../../../shared/ui/editor/planField';

export type { EpicApi } from './epicApi';

/** The writes an epic dialog makes, one at a time and in this order by the dialog. */
export interface EpicDialogProps {
  epic: Epic;
  /** Draws a task in the progress table. The caller supplies it. */
  renderTask: ProgressTaskRenderer;
  /** Every task of the project, read when the dialog is shown and kept up to date by the board. */
  tasks: readonly TaskSummary[];
  api: EpicApi;
  projectId?: string;
  onOpenTask: (taskId: number) => void;
  onClose: () => void;
  onSavingChange?: (saving: boolean) => void;
  /** Tells that the epic may have changed outside the dialog; it then follows the latest. */
  subscribe?: ChangeSubscription;
  /** Reads the latest epic without a loading state; null when it found nothing or failed. */
  load?: () => Promise<Epic | null>;
  /** Draws the field that plans the epic's tasks for a version. Its change is saved as the last step. */
  renderPlan?: RenderPlanField;
  /** Draws the log of the epic's run. */
  renderRunLog?: RunLogRenderer;
  /** Opens the epic's run log in the board's host after closing this editor. */
  onOpenRunLog?: () => void;
}

/** Connects the public epic editor contract to its state controller and display. */
export function EpicDialog({
  epic,
  tasks,
  api,
  projectId = '',
  onOpenTask,
  onClose,
  onSavingChange,
  renderTask,
  subscribe,
  load,
  renderPlan,
  renderRunLog,
  onOpenRunLog,
}: EpicDialogProps) {
  const state = useEpicEditor({
    epic,
    tasks,
    api,
    projectId,
    onOpenTask,
    onOpenRunLog,
    onClose,
    onSavingChange,
    subscribe,
    load,
  });
  return (
    <EpicEditorView
      epic={epic}
      state={state}
      renderTask={renderTask}
      renderPlan={renderPlan}
      renderRunLog={renderRunLog}
      hasRunLogAction={onOpenRunLog !== undefined}
      projectId={projectId}
    />
  );
}
