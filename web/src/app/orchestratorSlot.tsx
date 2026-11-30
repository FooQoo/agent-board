import { OrchestratorList } from '../features/orchestrators/OrchestratorList';
import { OrchestratorRequestHost } from '../features/orchestrators/OrchestratorRequests';

/** The sample-data mode and the demo have no server, so no chat can ask there. */
const serverless = import.meta.env.MODE === 'mock' || import.meta.env.MODE === 'demo';

/** The decision card of a chat that asks to become an orchestrator, above the width switch. */
export function OrchestratorRequestSlot({ projectId }: { projectId: string | null }) {
  if (serverless || !projectId) return null;
  return <OrchestratorRequestHost projectId={projectId} />;
}

/** The approved orchestrators, listed below the agents in the agent settings. */
export function OrchestratorListSlot({ projectId }: { projectId: string }) {
  if (serverless) return null;
  return <OrchestratorList projectId={projectId} />;
}
