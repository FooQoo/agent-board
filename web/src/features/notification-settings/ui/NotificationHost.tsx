import { lazy, Suspense, useEffect, useState, type ReactNode } from 'react';
import { switchModal } from '@/shared/lib/modals/modalSwitch';
import { useExclusiveModal } from '@/shared/lib/modals/useExclusiveModal';
import { onNotificationDialogRequest } from '../events';

// The dialog's code loads when it is first asked for, not with the board.
const NotificationDialog = lazy(() => import('./NotificationDialog'));

/** Keeps the phone notification dialog and opens it when the settings row asks. */
export function NotificationHost({ push }: { push?: ReactNode }) {
  const [open, setOpen] = useState(false);
  useEffect(
    () =>
      onNotificationDialogRequest(() => {
        switchModal(() => setOpen(true));
      }),
    [],
  );
  useExclusiveModal(open, { onClose: () => setOpen(false) });
  if (!open) return null;
  return (
    <Suspense fallback={null}>
      <NotificationDialog onClose={() => setOpen(false)} push={push} />
    </Suspense>
  );
}
