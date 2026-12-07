import type { ReactNode } from 'react';
import type { TaskSummary } from '../../../shared/api/contracts';
import { TaskAgentPicker } from '../assignee/TaskAgentPicker';

/**
 * The card's assigned agent and the run button, side by side in the detail header: the agent that
 * runs the card sits to the left of the button that runs it. The screen supplies the button as
 * `runButton`. `compact` is the phone sheet's size.
 */
export function TaskAgentRun({
  projectId,
  task,
  agentLocked = false,
  compact = false,
  runButton,
}: {
  projectId: string | null;
  task: TaskSummary;
  /** Disables the agent button (not the run button) while an agent works on the card. */
  agentLocked?: boolean;
  compact?: boolean;
  /** The button that runs the card, drawn to the right of the agent. */
  runButton?: ReactNode;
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
      {runButton}
    </div>
  );
}
