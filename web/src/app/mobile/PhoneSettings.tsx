import { type ReactNode, useEffect, useState } from 'react';
import { parseAsString, useQueryState } from 'nuqs';
import { SettingsDialog } from '../../features/settings/ui/SettingsDialog';
import type { PreferencesEndpoint } from '../../shared/preferences';
import type { SettingsSlotState } from '../../shared/ui/app-header/Header';
import { TutorialEntryRow } from '../onboarding/TutorialEntryRow';
import { requestTutorial } from '../onboarding/tutorialRequest';
import { ModeSettingsSection } from '../modeSlot';
import { NotificationSettingsRow } from '../notificationSlot';
import { AgentConnectionEntryRow } from '../../features/agent-connection/AgentConnectionEntryRow';
import { OrchestratorListSlot } from '../orchestratorSlot';
import { AgentConnectionSettings } from '../../features/agent-connection/AgentConnectionSettings';
import { onDismissSettingsSheets } from '../../shared/lib/sheets/dismissSheets';

/**
 * The settings dialog of the board's phone screen: the language and theme, and the row that shows
 * the guide again, and the notifications row, as on the PC board.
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
  // The project the board shows, from the same `project` query the board reads.
  const [projectId] = useQueryState('project', parseAsString);
  const [agentsOpen, setAgentsOpen] = useState(false);
  useEffect(() => onDismissSettingsSheets(() => setAgentsOpen(false)), []);
  return (
    <>
      <SettingsDialog
        open={open}
        onOpenChange={onOpenChange}
        restoreFocusRef={restoreFocusRef}
        preferencesEndpoint={preferencesEndpoint}
        kind="sheet"
        extra={
          <>
            <ModeSettingsSection projectId={projectId} />
            <div className="settings__entries">
              <TutorialEntryRow
                onStart={() => {
                  onOpenChange(false);
                  requestTutorial();
                }}
              />
              {preferencesEndpoint && projectId && (
                <AgentConnectionEntryRow
                  onOpen={() => {
                    onOpenChange(false);
                    setAgentsOpen(true);
                  }}
                />
              )}
              {notificationRow ??
                (preferencesEndpoint ? (
                  <NotificationSettingsRow onClose={() => onOpenChange(false)} />
                ) : null)}
            </div>
          </>
        }
      />
      {preferencesEndpoint && projectId && agentsOpen && (
        <AgentConnectionSettings
          key={projectId}
          projectId={projectId}
          onOpenChange={setAgentsOpen}
          restoreFocusRef={restoreFocusRef}
          kind="sheet"
          extra={<OrchestratorListSlot projectId={projectId} />}
        />
      )}
    </>
  );
}
