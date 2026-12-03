import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { PreviewBadge } from '@/shared/ui/preview-feature/PreviewBadge';
import { PreviewNotice } from '@/shared/ui/preview-feature/PreviewNotice';
import { Surface } from '@/shared/ui/surface/Surface';
import type { NotificationSettingsPatch } from '../model';
import type { NotificationSettingsState } from '../useNotificationSettings';
import { NotificationSettingsView } from './NotificationSettingsView';

/**
 * The dialog the "Notifications" row opens: a modal on the PC, a bottom sheet in a narrow
 * window. `push` is the control that turns notifications on for this phone; only a page that came
 * through the remote entrance has one.
 */
export function NotificationDialogView({
  kind,
  onClose,
  state,
  onChange,
  push,
  exclusive = true,
  restoreToBoard,
}: {
  kind: 'dialog' | 'sheet';
  onClose: () => void;
  state: NotificationSettingsState;
  onChange: (patch: NotificationSettingsPatch) => void;
  push?: ReactNode;
  exclusive?: boolean;
  restoreToBoard?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <Surface
      kind={kind}
      exclusive={exclusive}
      restoreToBoard={restoreToBoard}
      title={t('notifications.title')}
      badge={<PreviewBadge feature="notifications" decorative />}
      closeLabel={t('dialog.close')}
      onClose={onClose}
      className="notification-surface"
    >
      <PreviewNotice feature="notifications" className="notification-surface__stage" />
      {push ? <div className="settings__entries notification-surface__push">{push}</div> : null}
      <NotificationSettingsView state={state} onChange={onChange} />
    </Surface>
  );
}
