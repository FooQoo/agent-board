import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';

/**
 * The disabled Loading button that holds the run button's place and size until what decides it is
 * read, so the header does not move when the button settles.
 */
export function RunLoadingButton({ className }: { className?: string }) {
  const { t } = useTranslation();
  return (
    <Button
      type="button"
      size="s"
      variant="outline"
      className={className}
      data-run-loading=""
      busy
      onPointerDown={(event) => event.stopPropagation()}
    >
      {t('runLog.loadingRun')}
    </Button>
  );
}
