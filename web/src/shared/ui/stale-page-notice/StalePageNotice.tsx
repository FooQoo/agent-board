import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import './StalePageNotice.css';

/** The banner at the top of the page: a title and a line of text on the left, one button on the right. */
function TopNotice({
  title,
  body,
  action,
  onAction,
}: {
  title: string;
  body: string;
  action: string;
  onAction: () => void;
}) {
  // Rendered at the body, above any open dialog, so that it can be reached while a dialog is open.
  return createPortal(
    <div className="stale-page" role="alert">
      <div className="stale-page__text">
        <strong>{title}</strong>
        <span>{body}</span>
      </div>
      <Button type="button" variant="outline" size="s" onClick={onAction}>
        {action}
      </Button>
    </div>,
    document.body,
  );
}

/**
 * Shown when the server was restarted and this page holds an old token: its writes are refused, so the person
 * reloads the page to continue. The text says that anything typed here is lost on reload.
 */
export function StalePageNotice() {
  const { t } = useTranslation();
  return (
    <TopNotice
      title={t('stalePage.title')}
      body={t('stalePage.body')}
      action={t('stalePage.reload')}
      onAction={() => window.location.reload()}
    />
  );
}

/**
 * Shown in place of a part of the page whose code could not be fetched (the server was stopped, or the
 * connection dropped). The rest of the page keeps working; Retry fetches the part again.
 */
export function LoadFailedNotice({ onRetry }: { onRetry: () => void }) {
  const { t } = useTranslation();
  // In the flow of the part it replaces, not a fixed banner: several failed parts each show their own
  // notice where they are, and none of them covers the stale-page banner or another notice.
  return (
    <div className="load-failed" role="alert">
      <div className="stale-page__text">
        <strong>{t('loadFailed.title')}</strong>
        <span>{t('loadFailed.body')}</span>
      </div>
      <Button type="button" variant="outline" size="s" onClick={onRetry}>
        {t('loadFailed.retry')}
      </Button>
    </div>
  );
}
