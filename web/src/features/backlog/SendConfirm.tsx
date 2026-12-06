import { AlertTriangleIcon } from 'lucide-react';
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Checkbox } from '@/shared/ui/checkbox';
import { ConfirmPanel } from '@/shared/ui/confirm-panel';
import type { TaskSummary } from '../../shared/api/contracts';
import type { BacklogTarget } from './send';
import '../../shared/styles/backlog.css';

/**
 * The confirmation before cards with an open question are sent: it names those cards and needs a
 * check before it sends. A dialog on the PC board, a bottom sheet on the phone.
 */
export function SendConfirm({
  kind,
  to = 'todo',
  count,
  warned,
  busy,
  onConfirm,
  onCancel,
}: {
  kind: 'dialog' | 'sheet';
  /** The lane the cards go to; the texts name it. */
  to?: BacklogTarget;
  count: number;
  warned: readonly TaskSummary[];
  busy: boolean;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [ack, setAck] = useState(false);
  const ackId = useId();
  const lane = t(`column.${to}`);
  const k = to === 'todo' ? 'backlog' : 'backlog.move';
  return (
    <ConfirmPanel
      kind={kind}
      title={t(`${k}.confirmTitle`, { lane })}
      closeLabel={t('dialog.close')}
      className="backlog-send"
      message={<p className="backlog-send__scope">{t(`${k}.confirmScope`, { count, lane })}</p>}
      confirmLabel={t(to === 'todo' ? 'backlog.sendConfirm' : 'backlog.move.confirm', { lane })}
      confirmVariant="default"
      confirmDisabled={!ack}
      busyLabel={t('backlog.sending')}
      cancelLabel={t('backlog.cancel')}
      busy={busy}
      onConfirm={onConfirm}
      onCancel={onCancel}
    >
      <div className="backlog-send__warn" role="alert">
        <AlertTriangleIcon aria-hidden="true" />
        <div>
          <strong>{t('backlog.warnTitle')}</strong>
          <ul className="backlog-send__list">
            {warned.map((task) => (
              <li key={task.id}>
                <span className="backlog-send__id">#{task.id}</span> {task.title}
              </li>
            ))}
          </ul>
          <p>{t(`${k}.warnBody`)}</p>
          <div className="backlog-send__ack">
            <Checkbox
              id={ackId}
              checked={ack}
              onCheckedChange={(value) => setAck(value === true)}
            />
            <label htmlFor={ackId}>{t('backlog.warnAck')}</label>
          </div>
        </div>
      </div>
    </ConfirmPanel>
  );
}
