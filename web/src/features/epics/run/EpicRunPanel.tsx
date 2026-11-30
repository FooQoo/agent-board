import { useEffect, useState } from 'react';
import { type Agent, loadAgents } from '../../../shared/api/agents';
import { EpicRunControl } from './EpicRunControl';
import { useEpicRun } from './useEpicRun';

/** The run control of one epic, connected to the server. */
export function EpicRunPanel({ projectId, epicId }: { projectId: string; epicId: string }) {
  const { run, busy, error, start, stop, chooseAgent } = useEpicRun(projectId, epicId);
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
    <EpicRunControl
      run={run}
      agents={agents}
      busy={busy}
      error={error}
      onStart={() => void start()}
      onStop={() => void stop()}
      onAgent={(id) => void chooseAgent(id)}
    />
  );
}
