import { OrchestratorList } from '../features/orchestrators/OrchestratorList';

/** The sample-data mode and the demo have no server, so no chat can ask there. */
const serverless = import.meta.env.MODE === 'mock' || import.meta.env.MODE === 'demo';

/** The approved orchestrators, listed below the agents in the agent settings. */
export function OrchestratorListSlot({ projectId }: { projectId: string }) {
  if (serverless) return null;
  return <OrchestratorList projectId={projectId} />;
}
