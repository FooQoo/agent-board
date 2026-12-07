import { ChevronRightIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import type { PeriodicSummary } from './model/messages';
import { windowLabel } from './model/windowLabel';
import { scrollerOf } from './useScrollToTop';
import { isPlainPrimaryClick, openInPage, summaryResultHref } from './summaryResultLink';
import { SwipeTrash } from './SwipeTrash';
import type { SummariesController } from './useSummaries';
import { Button } from '@/shared/ui/button';
import { PreviewBadge } from '@/shared/ui/preview-feature/PreviewBadge';
import { PreviewNotice } from '@/shared/ui/preview-feature/PreviewNotice';
import { RowButton } from '@/shared/ui/row-button';
import { SpinnerIcon } from '@/shared/ui/spinner/Spinner';
import './summary.css';

type Variant = 'dialog' | 'sheet';

/**
 * The results of one summary. Each is a real link to the task's Results tab (see
 * `summaryResultHref`), so Enter, a new-tab click, and the keyboard all work. A tap that ends a
 * swipe is not a click on the link.
 */
function ResultList({
  summary,
  projectId,
  consumesClick,
  onOpenResult,
}: {
  summary: PeriodicSummary;
  projectId: string;
  consumesClick: () => boolean;
  onOpenResult?: (scrollTop: number) => void;
}) {
  const { t } = useTranslation();
  return (
    <ul className="summary-results" aria-label={t('messages.summary.resultsLabel')}>
      {summary.results.map((result, index) => {
        const href = summaryResultHref(projectId, result);
        const version =
          result.version === null
            ? t('messages.summary.versionUnknown')
            : t('messages.summary.version', { version: result.version });
        // A task can appear twice in a window (two results), so the position keeps the keys apart.
        return (
          <li key={`${result.taskId}-${index}`} className="summary-result">
            {href === null ? (
              <>
                <span className="summary-result__id">#{result.taskId}</span>
                <span className="summary-result__title">{result.title}</span>
              </>
            ) : (
              <a
                className="summary-result__link"
                href={href}
                aria-label={
                  result.version === null
                    ? t('messages.summary.openResults', { id: result.taskId, title: result.title })
                    : t('messages.summary.openResult', {
                        id: result.taskId,
                        version: result.version,
                        title: result.title,
                      })
                }
                onClick={(event) => {
                  if (consumesClick()) {
                    event.preventDefault();
                    return;
                  }
                  // A plain click opens the task here, with no page load; a modified click or a
                  // middle click is left to the browser (new tab, new window).
                  if (!isPlainPrimaryClick(event)) return;
                  event.preventDefault();
                  openInPage(href);
                  // The list's scroll position, so closing the task comes back to the same place.
                  const scroller = scrollerOf(event.currentTarget);
                  onOpenResult?.(scroller?.scrollTop ?? 0);
                }}
              >
                <span className="summary-result__id">#{result.taskId}</span>
                <span className="summary-result__text">
                  <span className="summary-result__title">{result.title}</span>
                  <span className="summary-result__meta">{version}</span>
                </span>
                <ChevronRightIcon className="summary-result__chevron" aria-hidden="true" />
              </a>
            )}
          </li>
        );
      })}
    </ul>
  );
}

interface ItemProps {
  summary: PeriodicSummary;
  projectId: string;
  variant: Variant;
  revealed: boolean;
  busy?: boolean;
  onReveal: (open: boolean) => void;
  onDismiss: () => void;
  onOpenResult?: (scrollTop: number) => void;
}

/**
 * One summary. On a phone it is a swipe row (`SwipeTrash`): a swipe to the left, or a tap on its
 * heading, shows the trash tile. On a PC the trash button is always shown inside the card, at the
 * right end of its heading.
 */
function SummaryItem({
  summary,
  projectId,
  variant,
  revealed,
  busy = false,
  onReveal,
  onDismiss,
  onOpenResult,
}: ItemProps) {
  const { t } = useTranslation();
  const label = windowLabel(summary.from, summary.to);
  const title = t('messages.summary.delete');
  const itemProps = {
    className: 'summary-item',
    'data-variant': variant === 'sheet' ? 'phone' : 'desktop',
    'data-revealed': revealed || undefined,
  };

  if (variant === 'dialog') {
    return (
      <li {...itemProps}>
        <div className="summary-item__body">
          <div className="summary-item__head">
            <span className="summary-item__window">{label}</span>
            <Button
              type="button"
              variant="ghost"
              size="s"
              iconOnly
              className="summary-item__trash"
              aria-label={title}
              title={title}
              aria-busy={busy || undefined}
              data-busy={busy ? '' : undefined}
              disabled={busy}
              onClick={onDismiss}
            >
              {busy ? <SpinnerIcon size="inherit" /> : <Trash2Icon aria-hidden="true" />}
            </Button>
          </div>
          <ResultList
            summary={summary}
            projectId={projectId}
            consumesClick={() => false}
            onOpenResult={onOpenResult}
          />
        </div>
      </li>
    );
  }
  return (
    <li {...itemProps}>
      <SwipeTrash
        revealed={revealed}
        busy={busy}
        onReveal={onReveal}
        onDismiss={onDismiss}
        label={title}
        bodyClassName="summary-item__body"
      >
        {({ consumesClick }) => (
          <>
            <RowButton
              type="button"
              className="summary-item__head"
              onClick={() => {
                if (busy || consumesClick()) return;
                onReveal(!revealed);
              }}
            >
              <span className="summary-item__window">{label}</span>
            </RowButton>
            <ResultList
              summary={summary}
              projectId={projectId}
              consumesClick={consumesClick}
              onOpenResult={onOpenResult}
            />
          </>
        )}
      </SwipeTrash>
    </li>
  );
}

/** The Summary tab's page: the summaries not dismissed, each with its trash. */
export function SummaryList({
  controller,
  variant,
  onOpenResult,
}: {
  controller: SummariesController;
  variant: Variant;
  /** A result was opened in the page; the list that holds the summaries closes. */
  onOpenResult?: (scrollTop: number) => void;
}) {
  const { t } = useTranslation();
  const [revealed, setRevealed] = useState<string | null>(null);
  const { summaries, loading, dismissFailed, dismiss } = controller;
  if (loading) return null;
  return (
    <>
      <div className="summary-stage">
        <PreviewBadge feature="summary" />
        <PreviewNotice feature="summary" />
      </div>
      {dismissFailed && (
        <p className="summary-error" role="alert">
          {t('messages.summary.dismissFailed')}
        </p>
      )}
      {summaries.length === 0 ? (
        <div className="summary-empty">
          <p className="summary-empty__title">{t('messages.summary.emptyTitle')}</p>
          <p className="summary-empty__body">{t('messages.summary.emptyBody')}</p>
        </div>
      ) : (
        <ul className="summary-list" aria-label={t('messages.summary.itemsLabel')}>
          {summaries.map((summary) => (
            <SummaryItem
              key={summary.id}
              summary={summary}
              projectId={controller.projectId}
              variant={variant}
              onOpenResult={onOpenResult}
              revealed={revealed === summary.id}
              busy={controller.pending?.has(summary.id) ?? false}
              onReveal={(open) => setRevealed(open ? summary.id : null)}
              onDismiss={() => dismiss(summary.id)}
            />
          ))}
        </ul>
      )}
    </>
  );
}
