import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import './ArchiveListFooter.css';

/** The i18n keys of the footer's lines, so another paged list can say what it lists. */
export interface ListFooterLabels {
  loadMoreError: string;
  loadingMore: string;
  end: string;
  retry: string;
}

const ARCHIVE_LABELS: ListFooterLabels = {
  loadMoreError: 'archive.loadMoreError',
  loadingMore: 'archive.loadingMore',
  end: 'archive.end',
  retry: 'archive.retry',
};

export interface ArchiveListFooterProps {
  hasMore: boolean;
  loadingMore: boolean;
  loadMoreFailed: boolean;
  onRetry: () => void;
  /** The class of the footer's box, so the PC list and the phone sheet each place it. */
  className?: string;
  /** The keys of the lines; the archive's by default. */
  labels?: ListFooterLabels;
  /** The test ID of the end line. */
  endTestId?: string;
}

/** Under the last row: loading the next page, the failure with a retry, or the end of the list. */
export function ArchiveListFooter({
  hasMore,
  loadingMore,
  loadMoreFailed,
  onRetry,
  className,
  labels = ARCHIVE_LABELS,
  endTestId = 'archive-end',
}: ArchiveListFooterProps) {
  const { t } = useTranslation();
  const box = className ? `archive-footer ${className}` : 'archive-footer';
  if (loadMoreFailed) {
    return (
      <div className={box} role="alert">
        <p>{t(labels.loadMoreError)}</p>
        <Button type="button" variant="outline" onClick={onRetry}>
          {t(labels.retry)}
        </Button>
      </div>
    );
  }
  if (loadingMore || hasMore) {
    return (
      <div className={box}>
        <Spinner size="sm" label={t(labels.loadingMore)} />
      </div>
    );
  }
  return (
    <p className={box} data-testid={endTestId}>
      {t(labels.end)}
    </p>
  );
}
