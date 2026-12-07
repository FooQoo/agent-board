import { BotIcon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../model/agents';
import { useNarrowViewport } from '../../lib/viewport/useNarrowViewport';
import { Button } from '../button';
import { ChoiceSurface } from '../choice-surface';
import { keepFocusOnPress } from '../keepFocus';
import { useToolLabel } from './useToolLabel';

/** The name of an agent's tool, as the settings call it. */
function ToolName({ tool }: { tool: string | null }) {
  return <>{useToolLabel(tool)}</>;
}

/**
 * The choice of an agent as a small chip, the name and the tool. Pressing it opens a drawer of the
 * agents, a dialog on the PC and a bottom sheet on a phone; choosing one closes the drawer and
 * reports it. The Ask AI form and the run log share it, so both choose an agent the same way.
 */
export function AgentChoiceChip({
  agents,
  chosen,
  title,
  disabled,
  label,
  onChoose,
  variant = 'outline',
  size = 's',
  keepFocus = false,
  emptyLabel,
}: {
  agents: readonly Agent[];
  /** The ID of the chosen agent, or `null` while none is. */
  chosen: string | null;
  /** The name of the choice, for the drawer and the chip's accessible name. */
  title: string;
  disabled?: boolean;
  /** How an agent is named in the drawer; its name by default. */
  label?: (agent: Agent) => string;
  onChoose: (agentId: string) => void;
  /** An outlined chip by default; a toolbar draws it like its other buttons. */
  variant?: 'outline' | 'ghost';
  size?: 's' | 'm';
  /**
   * A press leaves the focus where it is, for a chip beside a text field: on a touch screen a blur
   * closes the keyboard and moves the chip before the tap's click arrives (see `keepFocusOnPress`).
   */
  keepFocus?: boolean;
  /** What the chip shows while no agent is chosen; "Choose an agent" by default. */
  emptyLabel?: string;
}) {
  const { t } = useTranslation();
  const narrow = useNarrowViewport();
  const [open, setOpen] = useState(false);
  const current = agents.find((agent) => agent.id === chosen) ?? null;
  return (
    <>
      <Button
        type="button"
        variant={variant}
        size={size}
        className="agent-chip"
        disabled={disabled}
        aria-haspopup="dialog"
        aria-label={`${title}: ${current ? current.name : t('askAi.agentChoose')}`}
        {...(keepFocus ? keepFocusOnPress : {})}
        onClick={() => setOpen(true)}
      >
        <BotIcon aria-hidden="true" />
        <span className="agent-chip__name">
          {current ? current.name : (emptyLabel ?? t('askAi.agentChoose'))}
        </span>
        {current?.tool && (
          <span className="agent-chip__tool">
            <ToolName tool={current.tool} />
          </span>
        )}
      </Button>
      {open && (
        <ChoiceSurface
          kind={narrow ? 'sheet' : 'dialog'}
          title={title}
          closeLabel={t('dialog.close')}
          value={chosen}
          exclusive={false}
          options={agents.map((agent) => ({
            value: agent.id,
            label: label ? label(agent) : agent.name,
            title: agent.name,
            hint: <ToolName tool={agent.tool} />,
          }))}
          onChoose={(id) => {
            setOpen(false);
            onChoose(id);
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
