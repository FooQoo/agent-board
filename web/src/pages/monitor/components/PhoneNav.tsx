import { Suspense, useEffect, useRef, useState } from 'react';
import { closeActiveModal, switchModal } from '../../../shared/lib/modals/modalSwitch';
import type { HeaderSettings } from '../../../shared/ui/app-header/Header';
import { type PhoneNavItem, PhoneNavBar } from './PhoneNavBar';

export interface PhoneNavProps {
  /** The settings drawer the Settings item opens. */
  settings: HeaderSettings;
  /** The questions that wait for an answer (the count on Messages). */
  questionCount: number;
  /** No way to read the archive. */
  archiveDisabled: boolean;
  /** What the screen has open above the board, for the open item of the bar. */
  open: Exclude<PhoneNavItem, 'board' | 'settings'> | null;
  onMessages: () => void;
  onAsk: () => void;
  onArchive: () => void;
  /** Board: closes any non-exclusive screen state if needed. */
  onBoard?: () => void;
}

/**
 * The bottom bar with the settings drawer it opens. Every item switches drawers through the shared
 * exclusive modal rule so any open drawer (run logs, details, settings sub-sheets, confirmations,
 * or another tab's drawer) closes cleanly before the chosen one opens.
 */
export function PhoneNav({
  settings,
  questionCount,
  archiveDisabled,
  open,
  onMessages,
  onAsk,
  onArchive,
  onBoard,
}: PhoneNavProps) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  const restoreFocusRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    // A failed fetch is tried again when the drawer is first rendered.
    settings.preload?.().catch(() => {});
  }, [settings]);
  const current: PhoneNavItem = settingsOpen ? 'settings' : (open ?? 'board');
  return (
    <>
      <PhoneNavBar
        current={current}
        questionCount={questionCount}
        archiveDisabled={archiveDisabled}
        onBoard={() => closeActiveModal(() => onBoard?.())}
        onMessages={() => {
          if (current === 'messages') return;
          switchModal(onMessages);
        }}
        onAsk={() => {
          if (current === 'ask') return;
          switchModal(onAsk);
        }}
        onArchive={() => {
          if (current === 'archive') return;
          switchModal(onArchive);
        }}
        onSettings={() => {
          if (current === 'settings') return;
          switchModal(() => setSettingsOpen(true));
        }}
      />
      <Suspense fallback={null}>
        {settings.render({ open: settingsOpen, onOpenChange: setSettingsOpen, restoreFocusRef })}
      </Suspense>
    </>
  );
}
