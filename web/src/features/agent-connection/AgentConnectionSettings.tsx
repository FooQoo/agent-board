import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import { Surface } from '../../shared/ui/surface/Surface';
import { AgentIdentity } from '../../shared/ui/agent/AgentIdentity';
import { AgentDefaults } from './AgentDefaults';
import { AgentRegistrationForm } from './AgentRegistrationForm';
import { ExternalProviders } from './ExternalProviders';
import { loadAgents, type Agent } from '../../shared/api/agents';
import {
  forgetProviderLabels,
  loadProviders,
  type ExternalProvider,
} from '../../shared/api/providers';
import { prepareDefaultAgent, saveAgent, type AgentInput } from './api';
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
  const showWritten = (list: Agent[]) => {
    writes.current += 1;
    setAgents(list);
  };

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
    // An agent that gains a role becomes its default when the role has none, so read the marks
    // again; the saved agent is already shown if this read fails.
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
      await prepareDefaultAgent(projectId);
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
    >
      {failed ? <p role="alert">{t('agentConnection.loadFailed')}</p> : null}
      {!agents && !failed ? <p role="status">{t('agentConnection.loading')}</p> : null}
      {agents && (
        <>
          {!agents.some((agent) => agent.isExecutionDefault) && (
            <div className="agent-settings__default">
              <p>{t('agentConnection.defaultHelp')}</p>
              <Button
                type="button"
                variant="outline"
                disabled={preparing}
                onClick={() => void prepare()}
              >
                {t('agentConnection.prepareDefault')}
              </Button>
              {prepareFailed && <p role="alert">{t('agentConnection.saveFailed')}</p>}
            </div>
          )}
          <AgentDefaults projectId={projectId} agents={agents} onSaved={showWritten} />
          {edit === 'new' ? (
            <AgentRegistrationForm
              providers={providers}
              onSave={save}
              onClose={() => setEdit(null)}
            />
          ) : (
            <Button type="button" variant="outline" onClick={() => setEdit('new')}>
              {t('agentConnection.add')}
            </Button>
          )}
          <ul className="agent-settings__list">
            {agents.map((agent) => (
              <li key={agent.id}>
                <AgentIdentity agent={agent} />
                {edit && edit !== 'new' && edit.id === agent.id ? (
                  <AgentRegistrationForm
                    agent={agent}
                    providers={providers}
                    onSave={save}
                    onClose={() => setEdit(null)}
                  />
                ) : (
                  <div className="agent-settings__actions">
                    <Button type="button" size="s" variant="outline" onClick={() => setEdit(agent)}>
                      {t('agentConnection.edit')}
                    </Button>
                  </div>
                )}
              </li>
            ))}
          </ul>
          <ExternalProviders providers={providers} />
          {extra}
        </>
      )}
    </Surface>
  );
}
