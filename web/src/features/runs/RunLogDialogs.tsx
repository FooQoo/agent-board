import type { ProjectId } from '../../shared/api/contracts';
import { type AwaitingAnswerHook, RequestRunLog } from './log/RequestRunLog';
import { EpicRunLog } from './log/EpicRunLog';
import { RunTaskLog } from './RunTaskLog';
import type { LogTarget } from '@/shared/lib/run-log/openRunLog';

/**
 * Lazy-loaded switcher that mounts whichever run log dialog or sheet `RunLogHost` holds.
 * Kept out of the first-load bundle so the board opens without the run log's Markdown renderer.
 */
export function RunLogDialogs({
  kind,
  target,
  useAwaitingAnswer,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  target: LogTarget;
  useAwaitingAnswer?: AwaitingAnswerHook;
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
        useAwaitingAnswer={useAwaitingAnswer}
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
