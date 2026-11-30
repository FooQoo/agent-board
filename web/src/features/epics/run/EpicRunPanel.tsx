import { type ReactNode, useEffect, useState } from 'react';
import { type Agent, loadAgents } from '../../../shared/api/agents';
import { EpicRunControl } from './EpicRunControl';
import { useEpicRun } from './useEpicRun';

/** Draws the log of the run: the card whose session it is, and how to close it. */
export type RunLogRenderer = (target: {
  taskId: number;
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
  const { run, busy, error, start, stop, chooseAgent } = useEpicRun(projectId, epicId);
  const [logOpen, setLogOpen] = useState(false);
  const [agents, setAgents] = useState<Agent[]>([]);
  useEffect(() => {
    if (!projectId) return;
    let active = true;
    void loadAgents(projectId).then(
      (loaded) => {
        if (active) setAgents(loaded);
      },
      () => {},
    );
    return () => {
      active = false;
    };
  }, [projectId]);
  return (
    <>
      <EpicRunControl
        run={run}
        agents={agents}
        busy={busy}
        error={error}
        onStart={() => void start()}
        onStop={() => void stop()}
        onAgent={(id) => void chooseAgent(id)}
        onOpenLog={
          renderLog === undefined || run.anchorTaskId === null ? undefined : () => setLogOpen(true)
        }
      />
      {logOpen && renderLog && run.anchorTaskId !== null
        ? renderLog({ taskId: run.anchorTaskId, title: epicId, onClose: () => setLogOpen(false) })
        : null}
    </>
  );
}
