import type { ProjectId } from '../../../shared/api/contracts';
import { RequestRunLog } from '../messages/RequestRunLog';
import { EpicRunLog } from '../runlog/EpicRunLog';
import { RunTaskLog } from './RunTaskLog';
import type { LogTarget } from './runLogTarget';

/**
 * Lazy-loaded switcher that mounts whichever run log dialog or sheet `RunLogHost` holds.
 * Kept out of the first-load bundle so the board opens without the run log's Markdown renderer.
 */
export function RunLogDialogs({
  kind,
  target,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  target: LogTarget;
  onClose: () => void;
}) {
  if (target.kind === 'request') {
    return (
      <RequestRunLog
        kind={kind}
        projectId={target.projectId as ProjectId}
        requestId={target.requestId}
        title={target.title}
        exclusive={false}
        restoreToBoard
        onClose={onClose}
      />
    );
  }
  if (target.kind === 'epic' || target.epicId !== undefined) {
    return (
      <EpicRunLog
        kind={kind}
        projectId={target.projectId}
        epicId={target.epicId as string}
        title={target.title}
        readOnly={target.readOnly}
        exclusive={false}
        restoreToBoard
        onClose={onClose}
      />
    );
  }
  return (
    <RunTaskLog
      kind={kind}
      projectId={target.projectId}
      taskId={target.taskId}
      title={target.title}
      readOnly={target.readOnly}
      exclusive={false}
      restoreToBoard
      onClose={onClose}
    />
  );
}
