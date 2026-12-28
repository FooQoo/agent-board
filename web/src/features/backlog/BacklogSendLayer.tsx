import { TransientNotice } from '../../shared/ui/transient-notice/TransientNotice';
import type { BacklogMove } from './useBacklogMove';
import type { BacklogSend } from './useBacklogSend';

/** The notice of a failed send or move, for a screen that runs the send itself. */
export function BacklogSendLayer({ send }: { send: BacklogSend | BacklogMove }) {
  return (
    <>
      <TransientNotice message={send.notice} onDismiss={send.dismissNotice} />
      {'movedNotice' in send && (
        <TransientNotice
          tone="success"
          message={send.movedNotice}
          onDismiss={send.dismissMovedNotice}
        />
      )}
    </>
  );
}
