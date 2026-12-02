import type { ProjectId } from '../../../shared/api/contracts';
import { RunLogModal } from '../runlog/RunLogModal';
import { startBoardRun, stopBoardRun } from './runApi';

/**
 * The run log of a card's board run, with the stop button wired to the run's stop route. The screen
 * that opens it (the board, the phone list) hosts it, so it stays open when the card detail closes.
 */
export function RunTaskLog({
  kind,
  projectId,
  taskId,
  title,
  exclusive = true,
  restoreToBoard,
  onClose,
}: {
  kind: 'dialog' | 'sheet';
  projectId: ProjectId | string;
  taskId: number;
  title: string;
  exclusive?: boolean;
  restoreToBoard?: boolean;
  onClose: () => void;
}) {
  return (
    <RunLogModal
      kind={kind}
      projectId={projectId as ProjectId}
      taskId={taskId}
      title={title}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      onClose={onClose}
      onStart={(agentId) => startBoardRun(projectId, taskId, { agentId })}
      onStartOutOfOrder={() => startBoardRun(projectId, taskId, { ignoreOrder: true })}
      onStop={async () => {
        const failure = await stopBoardRun(projectId, taskId);
        if (failure === null) onClose();
        return failure;
      }}
    />
  );
}
