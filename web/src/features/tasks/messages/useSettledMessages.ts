import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ProjectId } from '@/shared/api/contracts';
import type { ChangedEvent, Message } from '@/shared/data/api/contracts';
import { queryKeys } from '@/shared/data/core/query-keys';
import { useReadQuery } from '@/shared/data/react';
import { useWrite } from '@/shared/data/react/use-write';
import { SETTLED_PAGE, type SettledApi } from './model/settled';

/** The files that change a project's messages, including the set-aside file, send this. */
function changesMessages(event: ChangedEvent): boolean {
  return event.changes.some((c) => c.resource === 'messages');
}

export interface SettledMessages {
  /** The finished messages read so far, newest first, without the ones set aside. */
  messages: readonly Message[];
  /** The IDs set aside, including the ones set aside just now. */
  setAside: ReadonlySet<string>;
  /** The first page has been read, so `more` says whether the list goes on. */
  ready: boolean;
  /** Another page follows the ones read. */
  more: boolean;
  /** The next page is being read. */
  loadingMore: boolean;
  /** The last set-aside failed: the message is back in the list. Cleared by the next one. */
  failed: boolean;
  /** The last read of the next page failed. Cleared by the next read that works. */
  loadFailed: boolean;
  /** Reads the next page, from the offset of the ones read so far. */
  loadMore: () => void;
  /** Hides the message at once and asks the server; a failure brings it back. */
  dismiss: (messageId: string) => void;
}

/**
 * The finished questions and requests of a project, ten at a time. The first page is read when the
 * list opens and again whenever the project's messages change; the next page is read
 * from the offset of the messages shown, and a change of the project starts again from the first
 * page. A message set aside is hidden before the server answers. The list asks for the next page by
 * itself when its end comes into sight; a second ask while one is being read is ignored.
 */
export function useSettledMessages(
  api: SettledApi | undefined,
  projectId: ProjectId,
  kind: Message['type'],
): SettledMessages {
  const [extra, setExtra] = useState<readonly Message[]>([]);
  const [more, setMore] = useState<boolean | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const [failed, setFailed] = useState(false);
  const [loadFailed, setLoadFailed] = useState(false);
  // The state settles only at the next render; this stops a second ask made before it.
  const reading = useRef(false);
  const query = useReadQuery({
    queryKey: [...queryKeys.messageSettled(projectId), kind],
    queryFn: () => (api as SettledApi).list(projectId, kind, SETTLED_PAGE, 0),
    enabled: api !== undefined,
    changedBy: (event) => event.projectId === projectId && changesMessages(event),
  });
  const first = query.data;
  // A fresh first page keeps the pages read after it, so a change event never takes the rest of the
  // list away (the messages are joined by ID); while none were read, "more" follows the first page.
  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new read of the first page matters.
  useEffect(() => {
    if (extra.length === 0) setMore(null);
  }, [first]);

  const write = useWrite<unknown, string>({
    mutationKey: ['message-set-aside', projectId, kind],
    mutationFn: (messageId) => (api as SettledApi).setAside(projectId, messageId),
    onMutate: (messageId) => {
      setFailed(false);
      setHidden((current) => new Set(current).add(messageId));
    },
    onError: (_error, messageId) => {
      setHidden((current) => {
        const next = new Set(current);
        next.delete(messageId);
        return next;
      });
      setFailed(true);
    },
  });
  const { mutate } = write;
  const dismiss = useCallback(
    (messageId: string) => {
      if (api) mutate(messageId);
    },
    [api, mutate],
  );

  const messages = useMemo(() => {
    const seen = new Set<string>();
    return [...(first?.messages ?? []), ...extra].filter((message) => {
      if (hidden.has(message.id) || seen.has(message.id)) return false;
      seen.add(message.id);
      return true;
    });
  }, [first, extra, hidden]);
  const setAside = useMemo(() => new Set([...(first?.setAside ?? []), ...hidden]), [first, hidden]);

  const hasMore = more ?? first?.more ?? false;
  const loadMore = useCallback(() => {
    if (!api || !first || reading.current) return;
    reading.current = true;
    setLoadingMore(true);
    // The server leaves the messages set aside out, so the offset is the number still shown.
    const offset = messages.length;
    void api
      .list(projectId, kind, SETTLED_PAGE, offset)
      .then((page) => {
        setExtra((current) => [...current, ...page.messages]);
        setMore(page.more);
      })
      .then(() => setLoadFailed(false))
      .catch(() => setLoadFailed(true))
      .finally(() => {
        reading.current = false;
        setLoadingMore(false);
      });
  }, [api, first, messages.length, projectId, kind]);

  return {
    messages,
    setAside,
    ready: first !== undefined,
    more: hasMore,
    loadingMore,
    failed,
    loadFailed,
    loadMore,
    dismiss,
  };
}
