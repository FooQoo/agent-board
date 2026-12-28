import type { ReactNode } from 'react';
import { SettingsDialog } from '@/features/settings';
import type { PreferencesEndpoint } from '../../shared/preferences';
import type { SettingsSlotState } from '../../shared/ui/app-header/Header';
import { NotificationSettingsRow } from '../notificationSlot';

/**
 * The settings dialog of the board's phone screen: the language and theme, and the notifications row, as on the PC board.
 * The notification dialog the row opens also holds the control that turns notifications on. The remote connection is set up on a PC, so it is not here.
 */
export function PhoneSettings({
  open,
  onOpenChange,
  restoreFocusRef,
  preferencesEndpoint,
  notificationRow,
}: SettingsSlotState & {
  preferencesEndpoint?: PreferencesEndpoint;
  /** Replaces the notifications row (for Stories). */
  notificationRow?: ReactNode;
}) {
  return (
    <SettingsDialog
      open={open}
      onOpenChange={onOpenChange}
      restoreFocusRef={restoreFocusRef}
      preferencesEndpoint={preferencesEndpoint}
      kind="sheet"
      extra={
        <div className="settings__entries">
          {notificationRow ??
            (preferencesEndpoint ? (
              <NotificationSettingsRow onClose={() => onOpenChange(false)} />
            ) : null)}
        </div>
      }
    />
  );
}
