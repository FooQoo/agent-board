import { type InfiniteData, useInfiniteQuery } from '@tanstack/react-query';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ProjectId } from '@/shared/api/contracts';
import type { ChangedEvent, Message } from '@/shared/data/api/contracts';
import { queryKeys } from '@/shared/data/core/query-keys';
import { useOptionalDataCore, useReadClient } from '@/shared/data/react';
import { useWrite } from '@/shared/data/react/use-write';
import { SETTLED_PAGE, type SettledApi, type SettledPage } from './model/settled';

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
  /** The message IDs whose set-aside request is currently waiting for a response. */
  pending?: ReadonlySet<string>;
  /** Reads the next page, after the cursor of the last page read. */
  loadMore: () => void;
  /** Asks the server to set the message aside; hides it on success and shows a failure otherwise. */
  dismiss: (messageId: string) => void;
  /**
   * Asks the server first and hides the message once it agreed: for a request, whose removal may
   * withdraw it or stop its plan, so the person sees a failure on the row and can try again. The
   * promise rejects when the server refused.
   */
  remove: (messageId: string) => Promise<void>;
}

type Pages = InfiniteData<SettledPage, string | null>;

/**
 * The finished questions and requests of a project, ten at a time, paged the way the archive is:
 * one infinite query per project and kind, and each next page read after the cursor the server
 * gave with the page before (`useArchivePages`). The list asks for the next page by itself when
 * its end comes into sight; a second ask while one is being read joins it. When the project's
 * messages change, the pages read are read again from the newest on, so none is lost; a change of
 * the project starts again from the first page. A message set aside is hidden before the server
 * answers.
 */
export function useSettledMessages(
  api: SettledApi | undefined,
  projectId: ProjectId,
  kind: Message['type'],
): SettledMessages {
  const client = useReadClient();
  const core = useOptionalDataCore();
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const [pending, setPending] = useState<ReadonlySet<string>>(new Set());
  const pendingRef = useRef(new Set<string>());
  const [failed, setFailed] = useState(false);
  const queryKey = useMemo(() => [...queryKeys.messageSettled(projectId), kind], [projectId, kind]);
  const query = useInfiniteQuery<SettledPage, Error, Pages, readonly unknown[], string | null>(
    {
      queryKey,
      queryFn: ({ pageParam }) =>
        (api as SettledApi).list(projectId, kind, SETTLED_PAGE, pageParam),
      initialPageParam: null,
      getNextPageParam: (last) => last.nextCursor,
      enabled: api !== undefined,
      gcTime: 0,
      retry: false,
    },
    client,
  );

  useEffect(() => {
    if (!core || api === undefined) return undefined;
    return core.subscribeChanges((event) => {
      if (event !== null && (event.projectId !== projectId || !changesMessages(event))) return;
      // A read in progress was cut at a cursor that may no longer be current, so it is cancelled
      // and the pages are read again from the newest on.
      void client
        .cancelQueries({ queryKey, exact: true })
        .then(() => client.invalidateQueries({ queryKey, exact: true }));
    });
  }, [core, client, api, projectId, queryKey]);

  const write = useWrite<unknown, string>({
    mutationKey: ['message-set-aside', projectId, kind],
    mutationFn: (messageId) => (api as SettledApi).setAside(projectId, messageId),
    onMutate: (messageId) => {
      setFailed(false);
      setPending((current) => new Set(current).add(messageId));
    },
    onSuccess: (_result, messageId) => {
      setHidden((current) => new Set(current).add(messageId));
    },
    onError: () => {
      setFailed(true);
    },
    onSettled: (_data, _error, messageId) => {
      pendingRef.current.delete(messageId);
      setPending((current) => {
        const next = new Set(current);
        next.delete(messageId);
        return next;
      });
    },
  });
  const { mutate } = write;
  const hide = useCallback((messageId: string) => {
    setHidden((current) => new Set(current).add(messageId));
  }, []);
  const removal = useWrite<unknown, string>({
    mutationKey: ['message-remove', projectId, kind],
    mutationFn: (messageId) => (api as SettledApi).setAside(projectId, messageId),
    onSuccess: (_result, messageId) => hide(messageId),
  });
  const { mutateAsync: removeAsync } = removal;
  const remove = useCallback(
    async (messageId: string) => {
      if (!api) return;
      await removeAsync(messageId);
    },
    [api, removeAsync],
  );
  const dismiss = useCallback(
    (messageId: string) => {
      if (!api || pendingRef.current.has(messageId)) return;
      pendingRef.current.add(messageId);
      mutate(messageId);
    },
    [api, mutate],
  );

  const pages = query.data?.pages;
  // A message that comes on two pages (the list changed between two reads) is kept once.
  const messages = useMemo(() => {
    const seen = new Set<string>();
    return (pages ?? [])
      .flatMap((page) => page.messages)
      .filter((message) => {
        if (hidden.has(message.id) || seen.has(message.id)) return false;
        seen.add(message.id);
        return true;
      });
  }, [pages, hidden]);
  const setAside = useMemo(
    () => new Set([...(pages?.[0]?.setAside ?? []), ...hidden]),
    [pages, hidden],
  );

  const { fetchNextPage, hasNextPage } = query;
  const loadMore = useCallback(() => {
    // A read in progress (a refresh, or a page) is joined, not asked twice.
    if (hasNextPage) void fetchNextPage({ cancelRefetch: false });
  }, [fetchNextPage, hasNextPage]);

  return {
    messages,
    setAside,
    ready: pages !== undefined,
    more: hasNextPage,
    loadingMore: query.isFetchingNextPage,
    failed,
    loadFailed: query.isFetchNextPageError,
    pending,
    loadMore,
    dismiss,
    remove,
  };
}
