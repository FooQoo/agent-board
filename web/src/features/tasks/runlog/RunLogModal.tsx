import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogDialog } from './RunLogDialog';
import { useRunLog } from './useRunLog';

/** A card's run log that follows the run it belongs to. */
export function RunLogModal({
  kind = 'dialog',
  projectId,
  taskId,
  title,
  workId,
  onClose,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId;
  taskId: number;
  title: string;
  /** An earlier run of the card; the latest run when absent. */
  workId?: number;
  onClose: () => void;
}) {
  const { log, status, error } = useRunLog(projectId, taskId, { workId });
  return (
    <RunLogDialog
      kind={kind}
      title={title}
      log={log}
      status={status}
      error={error}
      onClose={onClose}
    />
  );
}
