import { useCallback, useState, type ReactNode } from 'react';
import { EditDialog, setDraft } from '@/features/tasks';
import type { ChangeSubscription } from '../../shared/ui/editor/useFollowLatest';
import type { ActionDialogData } from '@/features/tasks';
import type { EpicRef, ProjectId, Task } from '../../shared/model/types';
import type { RenderPlanField } from '../../shared/ui/editor/planField';

export interface TaskPreviewDialogProps {
  task: Task;
  /** The card lives in the archive: the preview only reads. */
  archived?: boolean;
  projectId: ProjectId;
  renderEpicChip: (epic: EpicRef) => ReactNode;
  subscribeChanges?: ChangeSubscription;
  /** Reads the card and its text again, with its state as the Summary has it now. */
  loadTask: (projectId: ProjectId, card: Task) => Promise<Task | null>;
  /** Whether the board still lists the card; `null` when that is not known. */
  isTaskListed?: (projectId: ProjectId, id: number) => boolean | null;
  /** A draft was entered or left: the board should show it. */
  onChanged: () => void;
  onClose: () => void;
  onSavingChange?: (saving: boolean) => void;
  onSubmit: (data: ActionDialogData) => Promise<void>;
  /** Draws the planned-version field of the editor. */
  renderPlan?: RenderPlanField;
}

/**
 * The preview of a card, wired to the server: entering and leaving the draft, reading the card
 * again, and the card's state. An archived card makes the preview read-only, and so does a card
 * that leaves the board while the preview is open.
 */
export function TaskPreviewDialog({
  task,
  archived = false,
  projectId,
  loadTask,
  isTaskListed,
  onChanged,
  ...rest
}: TaskPreviewDialogProps) {
  // A card that was on the board when the preview opened and is not any more was archived.
  const [archivedWhileOpen, setArchivedWhileOpen] = useState(false);
  const reload = useCallback(async () => {
    const next = await loadTask(projectId, task);
    if (next && !archived && isTaskListed?.(projectId, task.id) === false)
      setArchivedWhileOpen(true);
    return next;
  }, [archived, isTaskListed, loadTask, projectId, task]);
  const enterDraft = useCallback(async () => {
    const { task: entered } = await setDraft(projectId, task.id, 'human');
    onChanged();
    return entered;
  }, [onChanged, projectId, task.id]);
  const leaveDraft = useCallback(async () => {
    await setDraft(projectId, task.id, null, { discard: true });
    onChanged();
  }, [onChanged, projectId, task.id]);
  return (
    <EditDialog
      task={task}
      projectId={projectId}
      readOnlyReason={archived || archivedWhileOpen ? 'archived' : undefined}
      enterDraft={enterDraft}
      leaveDraft={leaveDraft}
      reload={reload}
      {...rest}
    />
  );
}
