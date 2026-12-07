import type { ReactNode } from 'react';
import type { TaskSummary } from '../../shared/api/contracts';
import type { SectionSnapshot } from '../../shared/data/core/types';
import { RunTaskButton } from './RunTaskButton';
import { runSeedFrom } from './useRunTaskReads';

/**
 * Draws the run button of a card's detail header from the card's `document` section, which carries
 * what the button first shows. A screen hands this to the detail panel as its run button slot.
 */
export function renderRunTaskButton({
  projectId,
  task,
  disabled,
  document,
  compact,
}: {
  projectId: string | null;
  task: TaskSummary;
  disabled?: boolean;
  document: SectionSnapshot<'document'>;
  compact?: boolean;
}): ReactNode {
  return (
    <RunTaskButton
      projectId={projectId}
      task={task}
      disabled={disabled}
      compact={compact}
      seed={runSeedFrom(document)}
    />
  );
}
