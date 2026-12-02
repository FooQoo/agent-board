import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ImageOffIcon, LinkIcon, Maximize2Icon } from 'lucide-react';
import { ImageLightbox } from '../../../shared/ui/lightbox/ImageLightbox';
import { resultImageIds, type TaskResult } from '../../../shared/api/contracts';
import { openableUrl } from './openableUrl';
import { formatDateTime } from '../../../shared/lib/time/formatTime';
import type { TaskResultsState } from './useTaskResults';
import { PlanBox } from '../result-plans/PlanBox';
import './results.css';
import { Button } from '@/shared/ui/button';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import { RowButton } from '@/shared/ui/row-button';

/**
 * The results tab: what an agent delivered for the task, newest first. Each one shows its kind,
 * time, title, summary, image (tap to enlarge), and link. The link is text, because the artifact may exist
 * only on the PC, unless it is an http(s) URL, which opens in a new tab. `focusVersion` is scrolled to and highlighted.
 */
export function ResultsView({
  state,
  attachmentUrl,
  focusVersion,
  refreshFailed = false,
  onRetry,
}: {
  state: TaskResultsState;
  attachmentUrl: (attachmentId: string) => string;
  focusVersion?: number | null;
  /** The latest read failed; the results shown are the ones read before. */
  refreshFailed?: boolean;
  onRetry?: () => void;
}) {
  const { t } = useTranslation();
  const listRef = useRef<HTMLOListElement>(null);
  const openedAt = useRef(Date.now());
  // Pictures above the linked result change the layout as they load: for a moment after the view
  // opens, the linked result is scrolled to again, so it still is where the person looks.
  const settleFocus = () => {
    if (Date.now() - openedAt.current > 3000) return;
    listRef.current?.querySelector('[data-focused="true"]')?.scrollIntoView?.({ block: 'start' });
  };
  if (state.status === 'loading')
    return <Spinner size="lg" className="spinner-ui--centered" label={t('results.loading')} />;
  if (state.status === 'error')
    return (
      <div className="results__note" role="alert">
        <p>{t('results.failed')}</p>
        {onRetry && (
          <Button
            type="button"
            variant="outline"
            size="m"
            className="results__retry"
            onClick={onRetry}
          >
            {t('results.retry')}
          </Button>
        )}
      </div>
    );
  const newestFirst = [...state.results].sort((a, b) => b.version - a.version);
  const focus = focusVersion;
  const plans = state.plans ?? [];
  const planIds = new Set(plans.map((plan) => plan.id));
  const planless = newestFirst.filter((result) => !result.planId || !planIds.has(result.planId));
  const missing = focus != null && !state.results.some((result) => result.version === focus);
  return (
    <div className="results">
      {refreshFailed && (
        <div className="results__note" role="alert">
          <p>{t('results.refreshFailed')}</p>
          {onRetry && (
            <Button
              type="button"
              variant="outline"
              size="m"
              className="results__retry"
              onClick={onRetry}
            >
              {t('results.retry')}
            </Button>
          )}
        </div>
      )}
      {missing && (
        <p className="results__note" role="status">
          {t('results.versionMissing', { version: focus })}
        </p>
      )}
      {plans.length > 0 && (
        <div className="results__boxes">
          {plans.map((plan) => (
            <PlanBox key={plan.id} plan={plan}>
              <ol className="results__list">
                {newestFirst
                  .filter((result) => result.planId === plan.id)
                  .map((result) => (
                    <ResultItem
                      key={result.version}
                      result={result}
                      attachmentUrl={attachmentUrl}
                      focused={result.version === focus}
                    />
                  ))}
              </ol>
            </PlanBox>
          ))}
        </div>
      )}
      {state.results.length === 0 && plans.length === 0 && (
        <p className="results__note">{t('results.empty')}</p>
      )}
      <ol className="results__list" ref={listRef} onLoadCapture={settleFocus}>
        {planless.map((result) => (
          <ResultItem
            key={result.version}
            result={result}
            attachmentUrl={attachmentUrl}
            focused={result.version === focus}
          />
        ))}
      </ol>
    </div>
  );
}

function ResultItem({
  result,
  attachmentUrl,
  focused,
}: {
  result: TaskResult;
  attachmentUrl: (attachmentId: string) => string;
  focused: boolean;
}) {
  const { t } = useTranslation();
  const ref = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (focused) ref.current?.scrollIntoView?.({ block: 'start' });
  }, [focused]);
  const kind = t(`results.kind.${result.kind}`);
  return (
    <li
      ref={ref}
      className="results__item"
      data-result-version={result.version}
      data-focused={focused ? 'true' : undefined}
      aria-current={focused ? 'true' : undefined}
    >
      <div className="results__head">
        <span className="results__kind" data-kind={result.kind}>
          {kind}
        </span>
        <span className="results__version">
          {t('results.version', { version: result.version })}
        </span>
        <time className="results__at" dateTime={result.at}>
          {formatDateTime(result.at)}
        </time>
      </div>
      <h3 className="results__title">{result.title}</h3>
      <p className="results__summary">{result.summary}</p>
      <ResultImages result={result} attachmentUrl={attachmentUrl} />
      {result.link !== undefined && (
        <p className="results__link">
          <LinkIcon aria-hidden="true" />
          <span className="results__link-label">{t('results.link')}</span>
          <ResultLinkText link={result.link} />
        </p>
      )}
    </li>
  );
}

/**
 * The images of one result. One image is shown large; several are a strip of thumbnails that
 * scrolls sideways. Tapping any of them opens the enlarged view at that image, where the person can
 * swipe to the others.
 */
function ResultImages({
  result,
  attachmentUrl,
}: {
  result: TaskResult;
  attachmentUrl: (attachmentId: string) => string;
}) {
  const { t } = useTranslation();
  const ids = resultImageIds(result);
  const [zoom, setZoom] = useState<number | null>(null);
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set());
  if (ids.length === 0) return null;
  const many = ids.length > 1;
  const markFailed = (id: string) => setFailed((previous) => new Set(previous).add(id));
  const label = (index: number) =>
    many
      ? t('results.enlargeNth', {
          version: result.version,
          index: index + 1,
          count: ids.length,
        })
      : t('results.enlarge', { version: result.version });
  return (
    <>
      <div className={many ? 'results__strip' : undefined} data-image-count={ids.length}>
        {ids.map((id, index) =>
          failed.has(id) ? (
            <span key={id} className="results__missing">
              <ImageOffIcon aria-hidden="true" />
              {t('markdown.noImage')}
            </span>
          ) : (
            <RowButton
              key={id}
              type="button"
              className="results__image"
              aria-label={label(index)}
              onClick={() => setZoom(index)}
            >
              <img src={attachmentUrl(id)} alt="" loading="lazy" onError={() => markFailed(id)} />
              <Maximize2Icon aria-hidden="true" />
            </RowButton>
          ),
        )}
      </div>
      {zoom !== null && (
        <ImageLightbox
          images={ids.map((id) => ({ src: attachmentUrl(id), alt: result.summary }))}
          startIndex={zoom}
          label={label}
          onClose={() => setZoom(null)}
        />
      )}
    </>
  );
}

function ResultLinkText({ link }: { link: string }) {
  const href = openableUrl(link);
  if (href === null) return <span className="results__link-text">{link}</span>;
  return (
    <a
      className="results__link-text results__link-anchor"
      href={href}
      target="_blank"
      rel="noopener noreferrer"
    >
      {link}
    </a>
  );
}
