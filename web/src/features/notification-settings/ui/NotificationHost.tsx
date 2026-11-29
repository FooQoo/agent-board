import { lazy, Suspense, useEffect, useRef, useState, type ReactNode } from 'react';
import { onDismissSettingsSheets } from '@/shared/lib/sheets/dismissSheets';
import { onNotificationDialogRequest } from '../events';

// The dialog's code loads when it is first asked for, not with the board.
const NotificationDialog = lazy(() => import('./NotificationDialog'));

/** Keeps the phone notification dialog and opens it when the settings row asks. */
export function NotificationHost({ push }: { push?: ReactNode }) {
  const [open, setOpen] = useState(false);
  const returnRef = useRef<(() => void) | undefined>(undefined);
  useEffect(
    () =>
      onNotificationDialogRequest(({ onReturn }) => {
        returnRef.current = onReturn;
        setOpen(true);
      }),
    [],
  );
  // The phone bar switching tabs closes the sheet, so the chosen screen is the one on show.
  useEffect(() => onDismissSettingsSheets(() => setOpen(false)), []);
  if (!open) return null;
  return (
    <Suspense fallback={null}>
      <NotificationDialog
        onClose={() => {
          setOpen(false);
          returnRef.current?.();
        }}
        push={push}
      />
    </Suspense>
  );
}
