import type { TaskSummary } from '../../../shared/api/contracts';
import { TaskAgentPicker } from '../assignee/TaskAgentPicker';
import { RunTaskButton } from './RunTaskButton';
import type { RunSeed } from './useRunTaskReads';

/**
 * The card's assigned agent and the run button, side by side in the detail header: the agent that
 * runs the card sits to the left of the button that runs it. `compact` is the phone sheet's size.
 */
export function TaskAgentRun({
  projectId,
  task,
  disabled,
  agentLocked = false,
  compact = false,
  runSeed,
}: {
  projectId: string | null;
  task: TaskSummary;
  disabled?: boolean;
  /** Disables the agent button (not the run button) while an agent works on the card. */
  agentLocked?: boolean;
  compact?: boolean;
  /** What the card's Detail carries for the run button; see `RunTaskButton`. */
  runSeed?: RunSeed | null;
}) {
  return (
    // The header of a sheet is a drag area: a press on the agent or the button is not a drag.
    <div
      className="task-agent-run"
      data-compact={compact || undefined}
      data-agent={task.assignedAgent ? '' : undefined}
      onPointerDown={(event) => event.stopPropagation()}
    >
      {projectId && task.assignedAgent ? (
        <TaskAgentPicker
          key={`${projectId}:${task.id}`}
          projectId={projectId}
          taskId={task.id}
          agent={task.assignedAgent}
          phone={compact}
          readOnly={task.taskStatus === 'done'}
          locked={agentLocked}
        />
      ) : null}
      <RunTaskButton
        projectId={projectId}
        task={task}
        disabled={disabled}
        compact={compact}
        seed={runSeed}
      />
    </div>
  );
}
