import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { ApprovalDecision } from './model/messages';

/**
 * The answer of an approval request: a chat asks to manage the board, and a person approves or
 * denies it with one tap. The two choices are the same size, and neither is marked as the
 * default. The question's own text above names the tool, the folder, the session and the code.
 */
export function ApprovalChoices({
  disabled,
  failed,
  onDecide,
}: {
  disabled: boolean;
  failed: boolean;
  onDecide: (decision: ApprovalDecision) => void;
}) {
  const { t } = useTranslation();
  return (
    <section className="approval-choices" aria-label={t('messages.detail.approval.label')}>
      <p className="approval-choices__hint">{t('messages.detail.approval.hint')}</p>
      {failed && (
        <p className="message-detail__error" role="alert">
          {t('messages.detail.approval.failed')}
        </p>
      )}
      <div className="approval-choices__buttons">
        <Button
          type="button"
          variant="outline"
          size="l"
          disabled={disabled}
          onClick={() => onDecide('deny')}
        >
          {t('orchestrator.deny')}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="l"
          disabled={disabled}
          onClick={() => onDecide('approve')}
        >
          {t('orchestrator.approve')}
        </Button>
      </div>
    </section>
  );
}
