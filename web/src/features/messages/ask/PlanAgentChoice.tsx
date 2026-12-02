import { useTranslation } from 'react-i18next';
import { AgentChoiceChip } from '../../../shared/ui/agent/AgentChoiceChip';
import type { PlanAgentState } from './planAgents';

/**
 * The agent of a request that names no card: the agent that plans it and takes the cards the plan
 * makes. It is the shared agent chip, drawn in the toolbar right of the "Card" button like the other
 * buttons there; pressing it opens a drawer of the agents that have a tool. It starts on the planning
 * default.
 */
export function PlanAgentChoice({
  state,
  chosen,
  disabled,
  onChange,
}: {
  state: PlanAgentState;
  chosen: string | null;
  disabled?: boolean;
  onChange: (agentId: string) => void;
}) {
  const { t } = useTranslation();
  if (state.kind !== 'ready' || state.options.length === 0) return null;
  return (
    <AgentChoiceChip
      agents={state.options}
      chosen={chosen}
      title={t('askAi.agentLabel')}
      disabled={disabled}
      variant="ghost"
      size="m"
      keepFocus
      // The toolbar's other buttons read "Image" and "Card"; this one reads "Agent" until one is chosen.
      emptyLabel={t('askAi.agentLabel')}
      label={(agent) =>
        agent.id === state.defaultId ? t('askAi.agentDefault', { name: agent.name }) : agent.name
      }
      onChoose={onChange}
    />
  );
}

/** Why no agent is chosen, when none is: nobody plans by default, or the default has no tool. */
export function PlanAgentMissing({
  state,
  chosen,
}: {
  state: PlanAgentState;
  chosen: string | null;
}) {
  const { t } = useTranslation();
  if (state.kind !== 'ready' || chosen !== null) return null;
  return (
    <p className="ask-agent__missing" role="status">
      {t(
        state.options.length === 0
          ? 'askAi.agentMissingAll'
          : state.missing === 'role'
            ? 'askAi.agentMissingRole'
            : 'askAi.agentMissingTool',
      )}
    </p>
  );
}
