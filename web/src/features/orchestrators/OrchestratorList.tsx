import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Badge } from '../../shared/ui/badge';
import { Button } from '../../shared/ui/button';
import { loadOrchestrators, revokeOrchestrator, type Orchestrator } from './orchestratorApi';
import './orchestrators.css';

/**
 * The orchestrator connection of the project, in the agent settings: only whether a chat is
 * connected to manage the board. While one is, a Revoke button ends the connection at once. The
 * chats' own details (labels, folders, times) are not shown.
 */
export function OrchestratorList({ projectId }: { projectId: string }) {
  const { t } = useTranslation();
  const [items, setItems] = useState<Orchestrator[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [revokeFailed, setRevokeFailed] = useState(false);
  const [revoking, setRevoking] = useState(false);

  // Reads overlap (the first read, a focus, the read after a revoke, another project): only the
  // latest one may show its list, so an older answer that arrives last never brings back chats
  // of another project or from before a revoke.
  const latest = useRef(0);
  const refresh = useCallback(async () => {
    const read = ++latest.current;
    try {
      const list = await loadOrchestrators(projectId);
      if (read !== latest.current) return;
      setItems(list);
      setFailed(false);
    } catch {
      if (read === latest.current) setFailed(true);
    }
  }, [projectId]);

  useEffect(() => {
    void refresh();
    window.addEventListener('focus', refresh as () => void);
    return () => window.removeEventListener('focus', refresh as () => void);
  }, [refresh]);

  // One button ends the connection: every approved chat of the project is revoked.
  const revoke = async () => {
    if (!items || revoking) return;
    setRevoking(true);
    setRevokeFailed(false);
    try {
      await Promise.all(items.map((item) => revokeOrchestrator(projectId, item.id)));
      setItems([]);
    } catch {
      setRevokeFailed(true);
    } finally {
      // Whatever happened, read the list again: some revokes may have worked, and a list read while
      // the revoke was on its way may have brought a chat back.
      await refresh();
      setRevoking(false);
    }
  };

  const connected = items !== null && items.length > 0;
  return (
    <section className="orchestrator-list" aria-label={t('orchestrator.listTitle')}>
      <h3 className="orchestrator-list__title">{t('orchestrator.listTitle')}</h3>
      {failed ? <p role="alert">{t('orchestrator.listFailed')}</p> : null}
      {revokeFailed ? <p role="alert">{t('orchestrator.revokeFailed')}</p> : null}
      {items !== null && (
        <div className="orchestrator-list__row">
          <Badge variant={connected ? 'pending' : 'muted'}>
            {t(connected ? 'orchestrator.connected' : 'orchestrator.notConnected')}
          </Badge>
          {connected && (
            <Button
              type="button"
              size="s"
              variant="outline"
              disabled={revoking}
              onClick={() => void revoke()}
            >
              {t('orchestrator.revoke')}
            </Button>
          )}
        </div>
      )}
    </section>
  );
}
