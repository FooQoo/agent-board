import { useMemo } from 'react';
import type { ProjectId } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';
import type { MessageKindTab, MessagesApi } from './model/messages';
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
    const kept = open.filter(
      (message) => !ai.setAside.has(message.id) && !you.setAside.has(message.id),
    );
    return [...kept, ...ai.messages, ...you.messages];
  }, [open, settled, ai, you]);
  const listed = useMemo(() => shown.find((m) => m.id === openId) ?? null, [shown, openId]);
  return { shown, settled, listed };
}
