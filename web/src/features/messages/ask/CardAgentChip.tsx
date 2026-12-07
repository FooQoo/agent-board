import { BotIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../../shared/model/agents';
import { Button } from '../../../shared/ui/button';
import { keepFocusOnPress } from '../../../shared/ui/keepFocus';
import { useToolLabel } from '../../../shared/ui/agent/useToolLabel';
import type { PickerTask } from './pickerTasks';

function ToolName({ tool }: { tool: string }) {
  return <>{useToolLabel(tool)}</>;
}

/**
 * The agent of a request to a card: the card's own agent, drawn in the toolbar where the planning
 * agent is for a request with no card, and like it. It cannot be changed here, so pressing it opens
 * no drawer and reports why (`onLocked`). A card with no agent reads as the board shows it, by its
 * assignee.
 */
export function CardAgentChip({
  task,
  agents,
  disabled,
  onLocked,
}: {
  task: PickerTask;
  /** The project's agents, when they are read, for the tool of the card's agent. */
  agents: readonly Agent[];
  disabled?: boolean;
  onLocked: () => void;
}) {
  const { t } = useTranslation();
  const assigned = task.assignedAgent;
  const name = assigned ? assigned.name : t(`assignee.${task.assignee ?? 'ai'}`);
  const tool = assigned ? (agents.find((agent) => agent.id === assigned.id)?.tool ?? null) : null;
  return (
    <Button
      type="button"
      variant="ghost"
      size="m"
      className="agent-chip"
      disabled={disabled}
      aria-label={`${t('askAi.agentLabel')}: ${name}`}
      {...keepFocusOnPress}
      onClick={onLocked}
    >
      <BotIcon aria-hidden="true" />
      <span className="agent-chip__name">{name}</span>
      {tool && (
        <span className="agent-chip__tool">
          <ToolName tool={tool} />
        </span>
      )}
    </Button>
  );
}
