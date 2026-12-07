import { useTranslation } from 'react-i18next';
import { roleChoiceOf, type Agent } from '../../shared/model/agents';
import { AgentAvatar } from '../../shared/ui/agent/AgentIdentity';
import { useToolLabel } from '../../shared/ui/agent/useToolLabel';
import { Badge } from '../../shared/ui/badge';
import { Button } from '../../shared/ui/button';

/**
 * One agent on one row: its name, and under it chips for the tool, the role, the limit of sessions
 * at once, and whether it is connected. The row opens its editing; the role and the limit are
 * changed there. The chips say the same words as the chips of a stopped card: one outline recipe for the facts (tool, role,
 * limit); only the state chip carries a color.
 */
export function AgentRow({
  agent,
  editing,
  onEdit,
}: {
  agent: Agent;
  /** The row's form is open below it. */
  editing: boolean;
  onEdit: () => void;
}) {
  const { t } = useTranslation();
  const toolLabel = useToolLabel(agent.tool);
  const role = roleChoiceOf(agent.roles);
  return (
    <div className="agent-row">
      <div className="agent-row__main">
        <span className="agent-row__name">
          <AgentAvatar id={agent.id} name={agent.name} />
          <strong>{agent.name}</strong>
        </span>
        <span className="agent-row__chips">
          <Badge variant="outline">{agent.tool ? toolLabel : t('agentConnection.tool.none')}</Badge>
          <Badge variant="outline">
            {role === 'none'
              ? t('agentConnection.role.noneChip')
              : t(`agentConnection.role.${role}`)}
          </Badge>
          <Badge variant="outline">
            {t('agentConnection.limitChip', { count: agent.maxSessions })}
          </Badge>
          <Badge variant={agent.connection ? 'pending' : 'muted'}>
            {t(agent.connection ? 'agentConnection.connected' : 'agentConnection.disconnected')}
          </Badge>
        </span>
      </div>
      {!editing && (
        <Button type="button" size="s" variant="outline" onClick={onEdit}>
          {t('agentConnection.edit')}
        </Button>
      )}
    </div>
  );
}
