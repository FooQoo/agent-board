import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import { DialogActions } from '../../shared/ui/dialog-actions';
import { Surface } from '../../shared/ui/surface/Surface';
import { AgentRegistrationForm } from './AgentRegistrationForm';
import { AgentRow } from './AgentRow';
import { loadAgents, type Agent } from '../../shared/model/agents';
import {
  forgetProviderLabels,
  loadProviders,
  type ExternalProvider,
} from '../../shared/model/providers';
import { prepareFirstAgent, saveAgent, type AgentInput } from './api';
import './agent-connection.css';

export function AgentConnectionSettings({
  onOpenChange,
  projectId,
  restoreFocusRef,
  kind = 'dialog',
  extra,
}: {
  onOpenChange: (open: boolean) => void;
  projectId: string;
  restoreFocusRef?: { current: HTMLElement | null };
  kind?: 'dialog' | 'sheet';
  /** More of the same settings, such as the approved orchestrators, shown below the agents. */
  extra?: ReactNode;
}) {
  const { t } = useTranslation();
  const [agents, setAgents] = useState<Agent[] | null>(null);
  const [providers, setProviders] = useState<ExternalProvider[]>([]);
  const [failed, setFailed] = useState(false);
  const [edit, setEdit] = useState<Agent | 'new' | null>(null);
  const [preparing, setPreparing] = useState(false);
  const [prepareFailed, setPrepareFailed] = useState(false);
  /** Counts the writes, so a list read after one write cannot replace a later write's list. */
  const writes = useRef(0);

  useEffect(() => {
    let active = true;
    let request = 0;
    const refresh = () => {
      const current = ++request;
      // The registry is a file the user edits; a failed read leaves the built-in tools.
      forgetProviderLabels();
      void loadProviders().then(
        (loaded) => {
          if (active && current === request) setProviders(loaded);
        },
        () => {},
      );
      void loadAgents(projectId).then(
        (loaded) => {
          if (!active || current !== request) return;
          setAgents(loaded);
          setFailed(false);
        },
        () => {
          if (active && current === request) setFailed(true);
        },
      );
    };
    refresh();
    window.addEventListener('focus', refresh);
    return () => {
      active = false;
      window.removeEventListener('focus', refresh);
    };
  }, [projectId]);

  const save = async (value: AgentInput) => {
    const id = edit && edit !== 'new' ? edit.id : undefined;
    const saved = await saveAgent(projectId, value, id);
    const write = ++writes.current;
    setAgents((current) =>
      id
        ? (current ?? []).map((item) => (item.id === id ? saved : item))
        : [...(current ?? []), saved],
    );
    // Read the list again, so the order and every agent's state match the server; the saved
    // agent is already shown if this read fails.
    void loadAgents(projectId).then(
      (list) => {
        if (writes.current === write) setAgents(list);
      },
      () => {},
    );
  };

  const prepare = async () => {
    if (preparing) return;
    setPreparing(true);
    setPrepareFailed(false);
    try {
      await prepareFirstAgent(projectId);
      setAgents(await loadAgents(projectId));
    } catch {
      setPrepareFailed(true);
    } finally {
      setPreparing(false);
    }
  };

  return (
    <Surface
      kind={kind}
      title={t('agentConnection.title')}
      closeLabel={t('dialog.close')}
      onClose={() => onOpenChange(false)}
      returnFocusTo={() => restoreFocusRef?.current ?? null}
      footer={
        agents && edit !== 'new' ? (
          <DialogActions>
            <Button type="button" variant="outline" onClick={() => setEdit('new')}>
              {t('agentConnection.add')}
            </Button>
          </DialogActions>
        ) : undefined
      }
    >
      {failed ? <p role="alert">{t('agentConnection.loadFailed')}</p> : null}
      {!agents && !failed ? <p role="status">{t('agentConnection.loading')}</p> : null}
      {agents && (
        <>
          {agents.length === 0 && (
            <div className="agent-settings__first">
              <p>{t('agentConnection.firstHelp')}</p>
              <Button
                type="button"
                variant="outline"
                disabled={preparing}
                onClick={() => void prepare()}
              >
                {t('agentConnection.prepareFirst')}
              </Button>
              {prepareFailed && <p role="alert">{t('agentConnection.saveFailed')}</p>}
            </div>
          )}
          {edit === 'new' ? (
            <AgentRegistrationForm
              providers={providers}
              onSave={save}
              onClose={() => setEdit(null)}
            />
          ) : null}
          <ul className="agent-settings__list">
            {agents.map((agent) => (
              <li key={agent.id}>
                <AgentRow
                  agent={agent}
                  editing={edit !== null && edit !== 'new' && edit.id === agent.id}
                  onEdit={() => setEdit(agent)}
                />
                {edit && edit !== 'new' && edit.id === agent.id && (
                  <AgentRegistrationForm
                    agent={agent}
                    providers={providers}
                    onSave={save}
                    onClose={() => setEdit(null)}
                  />
                )}
              </li>
            ))}
          </ul>
          {extra}
        </>
      )}
    </Surface>
  );
}
