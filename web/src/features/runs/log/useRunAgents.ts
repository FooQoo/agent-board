import { useEffect, useState } from 'react';
import { type Agent, loadAgents } from '../../../shared/model/agents';

/** The number of an agent ID (`A-<n>`), for ordering agents as the server does. */
function idNumber(id: string): number {
  const match = /^A-(\d+)$/.exec(id);
  return match ? Number(match[1]) : Number.MAX_SAFE_INTEGER;
}

/** The agents a run can be resumed with: live, with the execution role and a tool, in ID order. */
export function runAgentOptions(agents: readonly Agent[]): Agent[] {
  return agents
    .filter((agent) => agent.archivedAt === null && agent.roles.execution && agent.tool !== null)
    .sort((a, b) => idNumber(a.id) - idNumber(b.id));
}

/**
 * The agents the resume bar offers, read once when the log opens. An unreadable list leaves the bar
 * without a choice: the run still resumes with its own agent.
 */
export function useRunAgents(projectId: string, enabled = true): Agent[] {
  const [agents, setAgents] = useState<Agent[]>([]);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    void loadAgents(projectId).then(
      (loaded) => {
        if (active) setAgents(runAgentOptions(loaded));
      },
      () => {},
    );
    return () => {
      active = false;
    };
  }, [enabled, projectId]);
  return enabled ? agents : [];
}
