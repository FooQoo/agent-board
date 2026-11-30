import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '../../shared/ui/button';
import {
  answerOrchestratorRequest,
  loadOrchestratorRequests,
  type OrchestratorRequest,
} from '../../shared/api/orchestrators';
import './orchestrators.css';

/** How often a board that is open looks for a new request. */
const POLL_MS = 4000;

function minutesAgo(since: string, now: number): number {
  return Math.max(0, Math.floor((now - Date.parse(since)) / 60000));
}

function RequestCard({
  request,
  now,
  onAnswer,
}: {
  request: OrchestratorRequest;
  now: number;
  onAnswer(id: string, answer: 'approve' | 'deny'): Promise<void>;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const minutes = minutesAgo(request.createdAt, now);
  const answer = async (value: 'approve' | 'deny') => {
    if (busy) return;
    setBusy(true);
    setFailed(false);
    try {
      await onAnswer(request.id, value);
    } catch {
      setFailed(true);
      setBusy(false);
    }
  };
  return (
    <section className="orchestrator-request" aria-label={t('orchestrator.requestTitle')}>
      <h2 className="orchestrator-request__title">{t('orchestrator.requestTitle')}</h2>
      <p className="orchestrator-request__help">{t('orchestrator.requestBody')}</p>
      <dl className="orchestrator-request__facts">
        <dt>{t('orchestrator.tool')}</dt>
        <dd>{t(`agentConnection.tool.${request.tool}`)}</dd>
        <dt>{t('orchestrator.folder')}</dt>
        <dd className="orchestrator-request__path">{request.workingFolder}</dd>
        <dt>{t('orchestrator.session')}</dt>
        <dd>{request.sessionLabel}</dd>
        <dt>{t('orchestrator.phrase')}</dt>
        <dd>
          <code className="orchestrator-request__phrase">{request.phrase}</code>
          <span className="orchestrator-request__hint">{t('orchestrator.phraseHelp')}</span>
        </dd>
      </dl>
      <p className="orchestrator-request__age">
        {minutes < 1 ? t('orchestrator.ageNow') : t('orchestrator.age', { minutes })}
      </p>
      {failed ? <p role="alert">{t('orchestrator.answerFailed')}</p> : null}
      <div className="orchestrator-request__buttons">
        <Button type="button" variant="outline" disabled={busy} onClick={() => void answer('deny')}>
          {t('orchestrator.deny')}
        </Button>
        <Button type="button" disabled={busy} onClick={() => void answer('approve')}>
          {t('orchestrator.approve')}
        </Button>
      </div>
    </section>
  );
}

/**
 * The decision card of a chat that asks to become an orchestrator: what it is, where it runs, and
 * one tap to approve or deny. The server lists only requests that wait for a person, so a session
 * the board started never appears. The same card serves the PC and the phone.
 */
export function OrchestratorRequestHost({ projectId }: { projectId: string }) {
  const [requests, setRequests] = useState<OrchestratorRequest[]>([]);
  const [now, setNow] = useState(() => Date.now());

  const refresh = useCallback(async () => {
    try {
      setRequests(await loadOrchestratorRequests(projectId));
      setNow(Date.now());
    } catch {
      // A board without this endpoint, or a moment without a connection, shows no card.
    }
  }, [projectId]);

  useEffect(() => {
    setRequests([]);
    void refresh();
    const timer = window.setInterval(() => {
      if (document.visibilityState === 'visible') void refresh();
    }, POLL_MS);
    const onFocus = () => void refresh();
    window.addEventListener('focus', onFocus);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener('focus', onFocus);
    };
  }, [refresh]);

  const answer = async (id: string, value: 'approve' | 'deny') => {
    await answerOrchestratorRequest(projectId, id, value);
    setRequests((current) => current.filter((request) => request.id !== id));
  };

  if (requests.length === 0) return null;
  return (
    <div className="orchestrator-requests" role="region" aria-live="assertive">
      {requests.map((request) => (
        <RequestCard key={request.id} request={request} now={now} onAnswer={answer} />
      ))}
    </div>
  );
}
