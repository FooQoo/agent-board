import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import { Input } from '../../shared/ui/input';
import { AGENT_TOOLS, type Agent, type AgentTool } from '../../shared/api/agents';
import {
  EXTERNAL_TOOL_PREFIX,
  isExternalTool,
  type ExternalProvider,
} from '../../shared/api/providers';
import type { AgentInput } from './api';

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
  const roleId = useId();
  const toolId = useId();
  const [name, setName] = useState(agent?.name ?? '');
  const [role, setRole] = useState(agent?.role ?? '');
  const [tool, setTool] = useState<AgentTool | null>(agent?.tool ?? null);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);

  const save = async () => {
    if (saving || !name.trim()) return;
    setSaving(true);
    setFailed(false);
    try {
      await onSave({ name: name.trim(), role: role.trim(), tool });
      onClose();
    } catch {
      setFailed(true);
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
      <label htmlFor={roleId}>{t('agentConnection.role')}</label>
      <Input
        id={roleId}
        value={role}
        onChange={(event) => setRole(event.target.value)}
        maxLength={100}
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
      {failed && <p role="alert">{t('agentConnection.saveFailed')}</p>}
      <div className="agent-settings__actions">
        <Button type="button" variant="outline" disabled={saving} onClick={onClose}>
          {t('agentConnection.cancel')}
        </Button>
        <Button type="submit" disabled={saving || !name.trim()}>
          {t('agentConnection.save')}
        </Button>
      </div>
    </form>
  );
}
