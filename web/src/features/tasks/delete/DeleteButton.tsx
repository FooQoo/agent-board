import { Trash2Icon } from 'lucide-react';
import { forwardRef } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';

/** The trash button at the right end of the detail toolbar. */
export const DeleteButton = forwardRef<
  HTMLButtonElement,
  { onClick: () => void; action?: 'archive' | 'delete'; disabled?: boolean; showLabel?: boolean }
>(function DeleteButton({ onClick, action = 'delete', disabled = false, showLabel = false }, ref) {
  const { t } = useTranslation();
  return (
    <Button
      ref={ref}
      type="button"
      variant="ghost"
      size="s"
      iconOnly={!showLabel}
      className="detail__tool detail__tool--delete"
      aria-label={t(action === 'archive' ? 'archive.buttonLabel' : 'delete.buttonLabel')}
      title={t(action === 'archive' ? 'archive.buttonLabel' : 'delete.buttonLabel')}
      disabled={disabled}
      onClick={onClick}
    >
      <Trash2Icon aria-hidden="true" />
      {showLabel && <span>{t(action === 'archive' ? 'archive.submit' : 'delete.submit')}</span>}
    </Button>
  );
});
