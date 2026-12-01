import { type ReactNode, useState } from 'react';
import { EpicRunControl } from './EpicRunControl';
import { useEpicRun } from './useEpicRun';

/** Draws the log of the run: the epic whose run it is, and how to close it. */
export type RunLogRenderer = (target: {
  epicId: string;
  title: string;
  onClose: () => void;
}) => ReactNode;

/**
 * The run control of one epic, connected to the server. The log of the run is drawn by the
 * screen that composes it (`renderLog`); without one the control has no log button.
 */
export function EpicRunPanel({
  projectId,
  epicId,
  renderLog,
}: {
  projectId: string;
  epicId: string;
  renderLog?: RunLogRenderer;
}) {
  const run = useEpicRun(projectId, epicId);
  const [logOpen, setLogOpen] = useState(false);
  return (
    <>
      <EpicRunControl
        run={run}
        onOpenLog={renderLog === undefined || !run.hasRun ? undefined : () => setLogOpen(true)}
      />
      {logOpen && renderLog && run.hasRun
        ? renderLog({ epicId, title: epicId, onClose: () => setLogOpen(false) })
        : null}
    </>
  );
}
