import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Spinner } from '@/shared/ui/spinner/Spinner';
import './ArchiveListFooter.css';

/** The words of the footer; the archive's own are used for any left out. */
export interface ListFooterText {
  loadMoreError: string;
  loadingMore: string;
  end: string;
  retry: string;
}

export interface ArchiveListFooterProps {
  hasMore: boolean;
  loadingMore: boolean;
  loadMoreFailed: boolean;
  onRetry: () => void;
  /** The class of the footer's box, so the PC list and the phone sheet each place it. */
  className?: string;
  /** The words for another list read the same way, such as the finished messages. */
  text?: Partial<ListFooterText>;
}

/**
 * Under the last row of a list read a page at a time: loading the next page, the failure with a
 * retry, or the end of the list. The archive and the finished messages both use it.
 */
export function ArchiveListFooter({
  hasMore,
  loadingMore,
  loadMoreFailed,
  onRetry,
  className,
  text,
}: ArchiveListFooterProps) {
  const { t } = useTranslation();
  const words: ListFooterText = {
    loadMoreError: text?.loadMoreError ?? t('archive.loadMoreError'),
    loadingMore: text?.loadingMore ?? t('archive.loadingMore'),
    end: text?.end ?? t('archive.end'),
    retry: text?.retry ?? t('archive.retry'),
  };
  const box = className ? `archive-footer ${className}` : 'archive-footer';
  if (loadMoreFailed) {
    return (
      <div className={box} role="alert">
        <p>{words.loadMoreError}</p>
        <Button type="button" variant="outline" onClick={onRetry}>
          {words.retry}
        </Button>
      </div>
    );
  }
  if (loadingMore || hasMore) {
    return (
      <div className={box}>
        <Spinner size="sm" label={words.loadingMore} />
      </div>
    );
  }
  return (
    <p className={box} data-testid="archive-end">
      {words.end}
    </p>
  );
}
