import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { DialogActions } from '@/shared/ui/dialog-actions';
import type { StartCandidate } from './useStartAsk';
import { Surface } from '../../../shared/ui/surface/Surface';

/**
 * The question after a card was moved to Todo or Doing: start its agent now, or leave it. A dialog
 * on the PC board, a bottom sheet on the phone. Yes and No are equal buttons.
 */
export function StartConfirm({
  kind,
  task,
  busy,
  onYes,
  onNo,
}: {
  kind: 'dialog' | 'sheet';
  task: Pick<StartCandidate, 'id' | 'title' | 'assignedAgent'>;
  busy: boolean;
  onYes: () => void;
  onNo: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Surface
      kind={kind}
      title={t('startAsk.title')}
      closeLabel={t('dialog.close')}
      onClose={() => !busy && onNo()}
      dismissible={!busy}
      footer={
        <DialogActions>
          <Button type="button" variant="outline" disabled={busy} onClick={onNo}>
            {t('startAsk.no')}
          </Button>
          <Button type="button" disabled={busy} onClick={onYes}>
            {busy ? t('startAsk.starting') : t('startAsk.yes')}
          </Button>
        </DialogActions>
      }
    >
      <p>
        {t('startAsk.body', {
          id: task.id,
          title: task.title,
          agent: task.assignedAgent?.name ?? '',
        })}
      </p>
    </Surface>
  );
}
