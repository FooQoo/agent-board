import { ChevronDownIcon } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { AssignedAgent } from '../../../shared/api/contracts';
import { useOptionalDataCore } from '../../../shared/data/react/provider';
import { ChoiceSurface } from '../../../shared/ui/choice-surface';
import { TransientNotice } from '../../../shared/ui/transient-notice/TransientNotice';
import { AgentAvatar } from '../../../shared/ui/agent/AgentIdentity';
import { useToolLabel } from '../../../shared/ui/agent/useToolLabel';
import { loadAgents, type Agent } from '../../../shared/api/agents';
import { WriteError } from '../../../shared/api/writeErrors';
import { assignAgent } from '../api/edit';
import { RowButton } from '@/shared/ui/row-button';
import './task-agent.css';

/** The name of an agent's tool, as the settings call it. */
function ToolName({ tool }: { tool: string | null }) {
  return <>{useToolLabel(tool)}</>;
}

export function TaskAgentPicker({
  agent,
  projectId,
  taskId,
  phone = false,
  readOnly = false,
  locked = false,
}: {
  agent: AssignedAgent;
  projectId: string;
  taskId: number;
  phone?: boolean;
  readOnly?: boolean;
  /** Keeps the button but disables it, for a card an agent is working on. */
  locked?: boolean;
}) {
  const { t } = useTranslation();
  const core = useOptionalDataCore();
  const [open, setOpen] = useState(false);
  const [options, setOptions] = useState<Agent[] | null>(null);
  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState<{ message: string; tone: 'success' | 'error' } | null>(null);
  const dismissNotice = useCallback(() => setNotice(null), []);

  useEffect(() => {
    if (!open) return;
    let active = true;
    void loadAgents(projectId).then(
      (agents) => {
        if (active) setOptions(agents);
      },
      () => {
        if (!active) return;
        setOpen(false);
        setNotice({ message: t('agentConnection.loadFailed'), tone: 'error' });
      },
    );
    return () => {
      active = false;
    };
  }, [open, projectId, t]);

  const openPicker = (next: boolean) => {
    if (next) {
      setOptions(null);
    }
    setOpen(next);
  };

  const choose = async (id: string) => {
    const chosen = options?.find((option) => option.id === id);
    openPicker(false);
    if (!chosen || chosen.id === agent.id || saving) return;
    setSaving(true);
    try {
      await assignAgent(projectId, taskId, chosen.id);
      await core?.refreshSummary(projectId);
      setNotice({ message: t('agentConnection.assigned', { name: chosen.name }), tone: 'success' });
    } catch (error) {
      // A change of an epic's card changes every open card of the epic, so a running one stops it.
      const running =
        error instanceof WriteError && error.code === 'epic_card_running'
          ? /#(\d+)/.exec(error.detail ?? '')?.[1]
          : undefined;
      setNotice({
        message: running
          ? t('agentConnection.epicCardRunning', { id: running })
          : t('agentConnection.assignFailed'),
        tone: 'error',
      });
    } finally {
      setSaving(false);
    }
  };

  const content = (
    <>
      <AgentAvatar {...agent} />
      <span>{agent.name}</span>
    </>
  );
  if (readOnly || !core) return <span className="task-agent">{content}</span>;
  const trigger = (
    <RowButton
      type="button"
      className="task-agent task-agent--trigger"
      aria-label={`${t('agentConnection.reassign')} · ${agent.name}`}
      aria-haspopup="dialog"
      title={locked ? t('detail.lockedRunning') : undefined}
      disabled={saving || locked}
      onClick={() => openPicker(true)}
    >
      {content}
      <ChevronDownIcon size={14} aria-hidden="true" />
    </RowButton>
  );

  return (
    <>
      {trigger}
      {open && options && !locked && (
        <ChoiceSurface
          kind={phone ? 'sheet' : 'dialog'}
          title={t('agentConnection.reassign')}
          closeLabel={t('dialog.close')}
          // The chooser opens over the detail panel (a drawer on a phone), which stays open under it.
          exclusive={false}
          value={agent.id}
          options={options.map((option) => ({
            value: option.id,
            label: option.name,
            title: option.name,
            hint: <ToolName tool={option.tool} />,
          }))}
          onChoose={(id) => void choose(id)}
          onClose={() => openPicker(false)}
        />
      )}
      <TransientNotice
        message={notice?.message ?? null}
        tone={notice?.tone}
        onDismiss={dismissNotice}
      />
    </>
  );
}
