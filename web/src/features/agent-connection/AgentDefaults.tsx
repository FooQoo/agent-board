import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { Agent } from '../../shared/api/agents';
import { refusalReason, saveDefaults, type DefaultsInput } from './api';

type Role = 'planning' | 'execution';

/**
 * The default agent of each role, chosen among the agents that have the role. A change is saved
 * at once and answers the whole list, since the mark moves from one agent to another.
 */
export function AgentDefaults({
  projectId,
  agents,
  onSaved,
}: {
  projectId: string;
  agents: readonly Agent[];
  onSaved(agents: Agent[]): void;
}) {
  const { t } = useTranslation();
  const titleId = useId();
  const [saving, setSaving] = useState(false);
  /** `null` while nothing failed; otherwise the server's reason, or `''` when it gave none. */
  const [failure, setFailure] = useState<string | null>(null);

  const save = async (value: DefaultsInput) => {
    // The pickers stay enabled while a change is saved, so keyboard focus stays on them.
    if (saving) return;
    setSaving(true);
    setFailure(null);
    try {
      onSaved(await saveDefaults(projectId, value));
    } catch (error) {
      setFailure(refusalReason(error) ?? '');
    } finally {
      setSaving(false);
    }
  };

  return (
    <section className="agent-settings__defaults" aria-labelledby={titleId}>
      <h3 id={titleId}>{t('agentConnection.defaults.title')}</h3>
      <div className="agent-settings__default-fields">
        {(['planning', 'execution'] as const).map((role) => (
          <DefaultField
            key={role}
            role={role}
            agents={agents}
            onChange={(id) => void save({ [role]: id })}
          />
        ))}
      </div>
      {failure !== null && (
        <p role="alert" className="agent-settings__warning">
          {failure || t('agentConnection.defaults.saveFailed')}
        </p>
      )}
    </section>
  );
}

function DefaultField({
  role,
  agents,
  onChange,
}: {
  role: Role;
  agents: readonly Agent[];
  onChange(id: string): void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const candidates = agents.filter((agent) => agent.roles[role]);
  const current = agents.find((agent) =>
    role === 'planning' ? agent.isPlanningDefault : agent.isExecutionDefault,
  );
  return (
    <div className="agent-settings__default-field">
      <label htmlFor={id}>{t(`agentConnection.defaults.${role}`)}</label>
      <select
        id={id}
        className="agent-settings__tool"
        value={current?.id ?? ''}
        disabled={candidates.length === 0}
        onChange={(event) => {
          if (event.target.value) onChange(event.target.value);
        }}
      >
        {current ? null : (
          <option value="">
            {t(
              candidates.length === 0
                ? 'agentConnection.defaults.noCandidate'
                : 'agentConnection.defaults.unset',
            )}
          </option>
        )}
        {candidates.map((agent) => (
          <option key={agent.id} value={agent.id}>
            {agent.name}
          </option>
        ))}
      </select>
    </div>
  );
}
