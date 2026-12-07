import { useTranslation } from 'react-i18next';
import { Button } from '../ui/button';

/** A usage that could not be read, with a way to try again. It is small: usage is not the tab's subject. */
export function UsageRetry({ message, onRetry }: { message: string; onRetry?: () => void }) {
  const { t } = useTranslation();
  return (
    <div
      className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground"
      role="alert"
    >
      <span className="min-w-0 break-words">{message}</span>
      {onRetry && (
        <Button type="button" variant="outline" size="s" onClick={onRetry}>
          {t('usage.retry')}
        </Button>
      )}
    </div>
  );
}
