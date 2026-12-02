import { useMemo, useRef } from 'react';
import type { ProjectId } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';
import type { MessageKindTab, MessagesApi } from './model/messages';
import { canSetAside } from './model/settled';
import { type SettledMessages, useSettledMessages } from './useSettledMessages';

/**
 * What the list shows: the open messages, with the answers a person set aside left out, and under
 * them the finished messages of each kind, ten at a time. `settled` gives each tab its finished
 * messages, "Show more", and the set-aside; it is `undefined` for a screen with no such routes,
 * which lists the open messages alone.
 */
export function useListedMessages(
  api: Pick<MessagesApi, 'settled'>,
  projectId: ProjectId,
  open: readonly Message[],
  openId: string | null,
): {
  shown: readonly Message[];
  settled: Record<MessageKindTab, SettledMessages> | undefined;
  /** The message with `openId` among the ones shown. */
  listed: Message | null;
} {
  const ai = useSettledMessages(api.settled, projectId, 'question');
  const you = useSettledMessages(api.settled, projectId, 'request');
  const settled = useMemo(
    () => (api.settled ? { fromAi: ai, fromYou: you } : undefined),
    [api.settled, ai, you],
  );
  const shown = useMemo(() => {
    if (!settled) return open;
    // Only a message that may be set aside is left out: an open question stays even if its ID is in the
    // set-aside file (an ID can be reused after the data is reset).
    const kept = open.filter(
      (message) =>
        !canSetAside(message) || !(ai.setAside.has(message.id) || you.setAside.has(message.id)),
    );
    return [...kept, ...ai.messages, ...you.messages];
  }, [open, settled, ai, you]);
  // The message in the detail stays resolvable while it is not on the pages read (a page reload, or
  // newer messages pushing it down): only setting it aside takes it away.
  const retained = useRef<Message | null>(null);
  const listed = useMemo(() => {
    const found = shown.find((m) => m.id === openId) ?? null;
    if (found) {
      retained.current = found;
      return found;
    }
    const last = retained.current;
    // Only a closed message can be pushed out by the paging; an open one that is gone was answered,
    // picked up or replaced, which takes the person back to the list.
    if (!settled || openId === null || last === null || last.id !== openId || last.turn !== null) {
      return null;
    }
    return ai.setAside.has(openId) || you.setAside.has(openId) ? null : last;
  }, [shown, settled, openId, ai.setAside, you.setAside]);
  return { shown, settled, listed };
}
