import { BotIcon } from 'lucide-react';
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import type { PlanAgentState } from './planAgents';

/**
 * The small menu of a request that names no card: the agent that plans it and takes the cards the
 * plan makes. It lists the agents with a tool and starts on the planning default. When no agent can
 * plan by default, it says so and points to the settings; sending waits until an agent is chosen.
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
  const id = useId();
  if (state.kind !== 'ready') return null;
  const blocked = chosen === null;
  return (
    <div className="ask-agent">
      {state.options.length > 0 && (
        <div className="ask-agent__row">
          <BotIcon className="ask-agent__icon" aria-hidden="true" />
          <label className="ask-agent__label" htmlFor={id}>
            {t('askAi.agentLabel')}
          </label>
          <select
            id={id}
            className="ask-agent__select"
            value={chosen ?? ''}
            disabled={disabled}
            onChange={(event) => onChange(event.target.value)}
          >
            {blocked && (
              <option value="" disabled>
                {t('askAi.agentChoose')}
              </option>
            )}
            {state.options.map((agent) => (
              <option key={agent.id} value={agent.id}>
                {agent.id === state.defaultId
                  ? t('askAi.agentDefault', { name: agent.name })
                  : agent.name}
              </option>
            ))}
          </select>
        </div>
      )}
      {blocked && (
        <p className="ask-agent__missing" role="status">
          {t(
            state.options.length === 0
              ? 'askAi.agentMissingAll'
              : state.missing === 'role'
                ? 'askAi.agentMissingRole'
                : 'askAi.agentMissingTool',
          )}
        </p>
      )}
    </div>
  );
}
