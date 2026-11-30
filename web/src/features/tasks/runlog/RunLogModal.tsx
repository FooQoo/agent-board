import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogDialog } from './RunLogDialog';
import { sendNote } from './sendNote';
import { useRunLog } from './useRunLog';

/** A card's run log that follows the run it belongs to. */
export function RunLogModal({
  kind = 'dialog',
  projectId,
  taskId,
  title,
  workId,
  onClose,
  onStop,
}: {
  kind?: 'dialog' | 'sheet';
  projectId: ProjectId;
  taskId: number;
  title: string;
  /** An earlier run of the card; the latest run when absent. */
  workId?: number;
  onClose: () => void;
  /** Stops the run; resolves to `null` when it stopped, else the reason it did not. */
  onStop?: () => Promise<string | null>;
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
      onStop={onStop}
      onSendNote={async (text) => {
        const outcome = await sendNote(projectId, taskId, text);
        return outcome.ok ? null : outcome.error;
      }}
    />
  );
}
