import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import { DialogActions } from '../../shared/ui/dialog-actions';
import { Input } from '../../shared/ui/input';
import { RadioGroup, RadioGroupItem } from '../../shared/ui/radio-group';
import {
  AGENT_ROLE_CHOICES,
  AGENT_TOOLS,
  roleChoiceOf,
  rolesOf,
  type Agent,
  type AgentRoleChoice,
  type AgentTool,
} from '../../shared/model/agents';
import {
  EXTERNAL_TOOL_PREFIX,
  isExternalTool,
  type ExternalProvider,
} from '../../shared/model/providers';
import { refusalReason, type AgentInput } from './api';

const NO_TOOL = 'none';

/**
 * A choice of one among a few, as the shared radio group: the options are laid out in a wrapping
 * row, so the form never needs a native menu.
 */
function OptionGroup({
  legend,
  value,
  options,
  onChange,
}: {
  legend: string;
  value: string;
  options: readonly { value: string; label: string }[];
  onChange: (value: string) => void;
}) {
  const group = useId();
  return (
    <fieldset className="agent-settings__group">
      <legend>{legend}</legend>
      <RadioGroup
        value={value}
        onValueChange={onChange}
        aria-label={legend}
        className="agent-settings__options"
      >
        {options.map((option) => (
          <label
            key={option.value}
            htmlFor={`${group}-${option.value}`}
            className="agent-settings__option"
          >
            <RadioGroupItem id={`${group}-${option.value}`} value={option.value} />
            <span>{option.label}</span>
          </label>
        ))}
      </RadioGroup>
    </fieldset>
  );
}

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
  const limitId = useId();
  const limitHintId = useId();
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
      <OptionGroup
        legend={t('agentConnection.tool.label')}
        value={tool ?? NO_TOOL}
        onChange={(value) => setTool(value === NO_TOOL ? null : (value as AgentTool))}
        options={[
          ...(agent?.tool ? [] : [{ value: NO_TOOL, label: t('agentConnection.tool.none') }]),
          ...AGENT_TOOLS.map((value) => ({ value, label: t(`agentConnection.tool.${value}`) })),
          ...providers.map((provider) => ({ value: provider.tool, label: provider.label })),
          ...(agent?.tool &&
          isExternalTool(agent.tool) &&
          !providers.some((p) => p.tool === agent.tool)
            ? [
                {
                  value: agent.tool as string,
                  label: t('agentConnection.tool.unregistered', {
                    id: agent.tool.slice(EXTERNAL_TOOL_PREFIX.length),
                  }),
                },
              ]
            : []),
        ]}
      />
      <OptionGroup
        legend={t('agentConnection.role.label')}
        value={role}
        onChange={(value) => setRole(value as AgentRoleChoice)}
        options={AGENT_ROLE_CHOICES.map((value) => ({
          value,
          label: t(`agentConnection.role.${value}`),
        }))}
      />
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
            aria-describedby={limitHintId}
            value={maxSessions}
            onChange={(event) => setMaxSessions(event.target.value)}
          />
          <p id={limitHintId} className="agent-settings__hint">
            {t('agentConnection.maxSessionsHint')}
          </p>
        </>
      )}
      {failure !== null && <p role="alert">{failure || t('agentConnection.saveFailed')}</p>}
      <DialogActions size="s">
        <Button type="button" variant="outline" disabled={saving} onClick={onClose}>
          {t('agentConnection.cancel')}
        </Button>
        <Button type="submit" disabled={saving || !name.trim() || !validLimit}>
          {t('agentConnection.save')}
        </Button>
      </DialogActions>
    </form>
  );
}
