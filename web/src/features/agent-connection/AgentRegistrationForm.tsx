import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import { Input } from '../../shared/ui/input';
import {
  AGENT_ROLE_CHOICES,
  AGENT_TOOLS,
  roleChoiceOf,
  rolesOf,
  type Agent,
  type AgentRoleChoice,
  type AgentTool,
} from '../../shared/api/agents';
import {
  EXTERNAL_TOOL_PREFIX,
  isExternalTool,
  type ExternalProvider,
} from '../../shared/api/providers';
import { refusalReason, type AgentInput } from './api';

export function AgentRegistrationForm({
  agent,
  providers = [],
  onSave,
  onClose,
}: {
  agent?: Agent;
  /** The external providers the user registered; each is a tool to choose. */
  providers?: ExternalProvider[];
  onSave(value: AgentInput): Promise<void>;
  onClose(): void;
}) {
  const { t } = useTranslation();
  const nameId = useId();
  const toolId = useId();
  const roleId = useId();
  const limitId = useId();
  const [name, setName] = useState(agent?.name ?? '');
  const [role, setRole] = useState<AgentRoleChoice>(agent ? roleChoiceOf(agent.roles) : 'none');
  const [tool, setTool] = useState<AgentTool | null>(agent?.tool ?? null);
  const [maxSessions, setMaxSessions] = useState(String(agent?.maxSessions ?? 3));
  const limit = Number(maxSessions);
  const validLimit = Number.isInteger(limit) && limit >= 1 && limit <= 0xffffffff;
  const [saving, setSaving] = useState(false);
  /** `null` while nothing failed; otherwise the server's reason, or `''` when it gave none. */
  const [failure, setFailure] = useState<string | null>(null);

  const save = async () => {
    if (saving || !name.trim() || !validLimit) return;
    setSaving(true);
    setFailure(null);
    try {
      await onSave({
        name: name.trim(),
        roles: rolesOf(role),
        tool,
        ...(agent && { maxSessions: limit }),
      });
      onClose();
    } catch (error) {
      setFailure(refusalReason(error) ?? '');
    } finally {
      setSaving(false);
    }
  };

  return (
    <form
      className="agent-settings__form"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <label htmlFor={nameId}>{t('agentConnection.name')}</label>
      <Input
        id={nameId}
        value={name}
        onChange={(event) => setName(event.target.value)}
        maxLength={50}
        required
      />
      <label htmlFor={toolId}>{t('agentConnection.tool.label')}</label>
      <select
        id={toolId}
        className="agent-settings__tool"
        value={tool ?? ''}
        onChange={(event) => setTool((event.target.value || null) as AgentTool | null)}
      >
        {agent?.tool ? null : <option value="">{t('agentConnection.tool.none')}</option>}
        {AGENT_TOOLS.map((value) => (
          <option key={value} value={value}>
            {t(`agentConnection.tool.${value}`)}
          </option>
        ))}
        {providers.map((provider) => (
          <option key={provider.tool} value={provider.tool}>
            {provider.label}
          </option>
        ))}
        {agent?.tool &&
        isExternalTool(agent.tool) &&
        !providers.some((p) => p.tool === agent.tool) ? (
          <option value={agent.tool}>
            {t('agentConnection.tool.unregistered', {
              id: agent.tool.slice(EXTERNAL_TOOL_PREFIX.length),
            })}
          </option>
        ) : null}
      </select>
      <label htmlFor={roleId}>{t('agentConnection.role.label')}</label>
      <select
        id={roleId}
        className="agent-settings__tool"
        value={role}
        onChange={(event) => setRole(event.target.value as AgentRoleChoice)}
      >
        {AGENT_ROLE_CHOICES.map((value) => (
          <option key={value} value={value}>
            {t(`agentConnection.role.${value}`)}
          </option>
        ))}
      </select>
      {agent && (
        <>
          <label htmlFor={limitId}>{t('agentConnection.maxSessions')}</label>
          <Input
            id={limitId}
            type="number"
            min={1}
            max={0xffffffff}
            step={1}
            required
            value={maxSessions}
            onChange={(event) => setMaxSessions(event.target.value)}
          />
        </>
      )}
      {failure !== null && <p role="alert">{failure || t('agentConnection.saveFailed')}</p>}
      <div className="agent-settings__actions">
        <Button type="button" variant="outline" disabled={saving} onClick={onClose}>
          {t('agentConnection.cancel')}
        </Button>
        <Button type="submit" disabled={saving || !name.trim() || !validLimit}>
          {t('agentConnection.save')}
        </Button>
      </div>
    </form>
  );
}
