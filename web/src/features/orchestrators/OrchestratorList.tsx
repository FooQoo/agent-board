import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import {
  loadOrchestrators,
  revokeOrchestrator,
  type Orchestrator,
} from '../../shared/api/orchestrators';
import './orchestrators.css';

/**
 * The approved chats of the project, in the agent settings: each with the `orchestrator` badge and
 * a Revoke button that ends the connection at once.
 */
export function OrchestratorList({ projectId }: { projectId: string }) {
  const { t, i18n } = useTranslation();
  const [items, setItems] = useState<Orchestrator[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [revokeFailed, setRevokeFailed] = useState(false);

  const refresh = useCallback(async () => {
    try {
      setItems(await loadOrchestrators(projectId));
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }, [projectId]);

  useEffect(() => {
    void refresh();
    window.addEventListener('focus', refresh as () => void);
    return () => window.removeEventListener('focus', refresh as () => void);
  }, [refresh]);

  const revoke = async (id: string) => {
    setRevokeFailed(false);
    try {
      await revokeOrchestrator(projectId, id);
      setItems((current) => (current ?? []).filter((item) => item.id !== id));
      // A list read while the revoke was on its way may have brought the chat back.
      await refresh();
    } catch {
      setRevokeFailed(true);
    }
  };

  const time = (iso: string) =>
    new Intl.DateTimeFormat(i18n.resolvedLanguage, {
      dateStyle: 'short',
      timeStyle: 'short',
    }).format(new Date(iso));

  return (
    <section className="orchestrator-list" aria-label={t('orchestrator.listTitle')}>
      <h3 className="orchestrator-list__title">{t('orchestrator.listTitle')}</h3>
      {failed ? <p role="alert">{t('orchestrator.listFailed')}</p> : null}
      {revokeFailed ? <p role="alert">{t('orchestrator.revokeFailed')}</p> : null}
      {items && items.length === 0 ? <p>{t('orchestrator.listEmpty')}</p> : null}
      <ul className="orchestrator-list__items">
        {(items ?? []).map((item) => (
          <li key={item.id} className="orchestrator-list__item">
            <span className="orchestrator-list__text">
              <strong>
                {item.sessionLabel}{' '}
                <span className="orchestrator-badge">{t('orchestrator.badge')}</span>
              </strong>
              <span>
                {t(`agentConnection.tool.${item.tool}`)} · {item.workingFolder}
              </span>
              <span>
                {item.approvedVia ? `${t(`orchestrator.approvedVia.${item.approvedVia}`)} · ` : ''}
                {t('orchestrator.lastActivity', { time: time(item.lastActivityAt) })}
              </span>
            </span>
            <Button type="button" size="s" variant="outline" onClick={() => void revoke(item.id)}>
              {t('orchestrator.revoke')}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}
