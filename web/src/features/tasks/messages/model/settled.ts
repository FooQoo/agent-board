import type { ProjectId } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';

/** How many finished messages a page reads, the first one and each one read at the end of the list. */
export const SETTLED_PAGE = 10;

/** One page of `GET .../messages/settled`. */
export interface SettledPage {
  /** Finished questions and requests, newest first, without the ones set aside. */
  messages: Message[];
  /** Another page follows. */
  more: boolean;
  /** Every ID a person set aside, so the open list can leave them out too. */
  setAside: string[];
}

/** The routes of the finished messages. A screen without them lists only the open ones. */
export interface SettledApi {
  /** `limit` messages of one kind from `offset`. */
  list: (
    projectId: ProjectId,
    kind: Message['type'],
    limit: number,
    offset: number,
  ) => Promise<SettledPage>;
  /** Sets a message aside from the lists; the record stays on disk. Safe to repeat. */
  setAside: (projectId: ProjectId, messageId: string) => Promise<unknown>;
}

/** Whether a message may be set aside: it is over, or it is an answer no AI has taken in yet. */
export function canSetAside(message: Message): boolean {
  return message.turn === null || (message.type === 'question' && message.turn === 'ai');
}

const isMessage = (value: unknown): value is Message => {
  const item = value as Partial<Message> | null;
  return (
    typeof item?.id === 'string' &&
    (item.type === 'question' || item.type === 'request') &&
    typeof item.title === 'string' &&
    typeof item.createdAt === 'string'
  );
};

/** Parses `GET .../messages/settled`; an entry that is not well formed is left out. */
export function parseSettled(value: unknown): SettledPage {
  const body = value as { messages?: unknown; more?: unknown; setAside?: unknown } | null;
  if (!Array.isArray(body?.messages)) throw new TypeError('The messages response is not valid.');
  return {
    messages: body.messages.filter(isMessage),
    more: body.more === true,
    setAside: Array.isArray(body.setAside)
      ? body.setAside.filter((id): id is string => typeof id === 'string')
      : [],
  };
}
