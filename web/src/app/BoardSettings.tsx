import { useState } from 'react';
import { parseAsString, useQueryState } from 'nuqs';
import { ConnectionEntryRow, ConnectionSettings } from '@/features/connections';
import { SettingsDialog } from '@/features/settings';
import { NotificationSettingsRow } from './notificationSlot';
import { usesRemoteSession } from './remote/session';
import type { PreferencesEndpoint } from '../shared/preferences';
import type { SettingsSlotState } from '../shared/ui/app-header/Header';

/** The board saves the language and theme on its own server; the sample-data mode and the demo have none. */
const boardPreferences: PreferencesEndpoint | undefined =
  import.meta.env.MODE === 'mock' || import.meta.env.MODE === 'demo'
    ? undefined
    : { url: '/api/preferences' };
/**
 * A phone connects to an `agboard serve` on this computer; the demo on a static site has none. A
 * page that itself came through the remote entrance does not show the connection either: it is
 * started and stopped on the computer, and its address and passcode stay off the remote screen.
 */
const phoneConnection = () => import.meta.env.MODE !== 'demo' && !usesRemoteSession();

/**
 * The settings dialog of the PC board and the dialogs its entry rows open (remote connection,
 * notifications, and color theme). Opening any child dialog closes Settings so only one
 * modal is on screen, and closing it returns to the board without reopening Settings.
 */
export function BoardSettings({ open, onOpenChange, restoreFocusRef }: SettingsSlotState) {
  const [connectionOpen, setConnectionOpen] = useState(false);
  // The project the board shows, from the same `project` query the board reads.
  const [projectId] = useQueryState('project', parseAsString);
  const withConnection = phoneConnection();
  return (
    <>
      <SettingsDialog
        open={open}
        onOpenChange={onOpenChange}
        restoreFocusRef={restoreFocusRef}
        preferencesEndpoint={boardPreferences}
        extra={
          <div className="settings__entries">
            {withConnection ? (
              <ConnectionEntryRow
                onOpen={() => {
                  onOpenChange(false);
                  setConnectionOpen(true);
                }}
              />
            ) : null}
            {boardPreferences ? (
              <NotificationSettingsRow onClose={() => onOpenChange(false)} />
            ) : null}
          </div>
        }
      />
      {withConnection ? (
        <ConnectionSettings
          open={connectionOpen}
          onOpenChange={setConnectionOpen}
          restoreFocusRef={restoreFocusRef}
          projectId={projectId}
        />
      ) : null}
    </>
  );
}
