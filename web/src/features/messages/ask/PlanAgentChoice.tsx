import { BotIcon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { ChoiceSurface } from '@/shared/ui/choice-surface';
import { useToolLabel } from '../../../shared/ui/agent/useToolLabel';
import { useNarrowViewport } from '../../../shared/lib/viewport/useNarrowViewport';
import type { PlanAgentState } from './planAgents';

/** The name of an agent's tool, as the settings call it. */
function ToolName({ tool }: { tool: string | null }) {
  return <>{useToolLabel(tool)}</>;
}

/**
 * The agent of a request that names no card: the agent that plans it and takes the cards the plan
 * makes. It is a small chip (the name and the tool) at the right of the line that says what a send
 * does; pressing it opens a drawer, a dialog on the PC and a bottom sheet on a phone, with the agents
 * that have a tool. It starts on the planning default.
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
  const narrow = useNarrowViewport();
  const [open, setOpen] = useState(false);
  if (state.kind !== 'ready' || state.options.length === 0) return null;
  const current = state.options.find((agent) => agent.id === chosen) ?? null;
  const name = (agent: { id: string; name: string }) =>
    agent.id === state.defaultId ? t('askAi.agentDefault', { name: agent.name }) : agent.name;
  return (
    <>
      <Button
        type="button"
        variant="outline"
        size="s"
        className="ask-agent__chip"
        disabled={disabled}
        aria-haspopup="dialog"
        aria-label={`${t('askAi.agentLabel')}: ${current ? current.name : t('askAi.agentChoose')}`}
        onClick={() => setOpen(true)}
      >
        <BotIcon aria-hidden="true" />
        <span className="ask-agent__name">{current ? current.name : t('askAi.agentChoose')}</span>
        {current?.tool && (
          <span className="ask-agent__tool">
            <ToolName tool={current.tool} />
          </span>
        )}
      </Button>
      {open && (
        <ChoiceSurface
          kind={narrow ? 'sheet' : 'dialog'}
          title={t('askAi.agentLabel')}
          closeLabel={t('dialog.close')}
          value={chosen}
          options={state.options.map((agent) => ({
            value: agent.id,
            label: name(agent),
            title: agent.name,
            hint: <ToolName tool={agent.tool} />,
          }))}
          onChoose={(id) => {
            setOpen(false);
            onChange(id);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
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
