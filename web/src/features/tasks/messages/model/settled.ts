import type { ProjectId } from '@/shared/api/contracts';
import type { Message } from '@/shared/data/api/contracts';

/** How many finished messages a page reads, the first one and each one read at the end of the list. */
export const SETTLED_PAGE = 10;

/** One page of `GET .../messages/settled`. */
export interface SettledPage {
  /** Finished questions and requests, newest first, without the ones set aside. */
  messages: Message[];
  /** The cursor of the next page; `null` on the last one. */
  nextCursor: string | null;
  /** Every ID a person set aside, so the open list can leave them out too. */
  setAside: string[];
}

/** The routes of the finished messages. A screen without them lists only the open ones. */
export interface SettledApi {
  /** `limit` messages of one kind after `cursor`, or from the newest when it is `null`. */
  list: (
    projectId: ProjectId,
    kind: Message['type'],
    limit: number,
    cursor: string | null,
  ) => Promise<SettledPage>;
  /** Sets a message aside from the lists; the record stays on disk. Safe to repeat. */
  setAside: (projectId: ProjectId, messageId: string) => Promise<unknown>;
}

/** Whether a message may be set aside: it is over, or it is an answer no AI has taken in yet. */
export function canSetAside(message: Message): boolean {
  return message.turn === null || (message.type === 'question' && message.turn === 'ai');
}

/**
 * Whether a set-aside ID hides this message from the open list. A request set aside stays hidden
 * whatever its state: the server withdrew it or stopped its plan first, and a stopped plan is
 * still listed as over for a while. An open question stays shown even if its ID is in the file
 * (an ID can be reused after the data is reset).
 */
export function hiddenBySetAside(message: Message, setAside: ReadonlySet<string>): boolean {
  if (!setAside.has(message.id)) return false;
  return message.type === 'request' || canSetAside(message);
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
  const body = value as { messages?: unknown; nextCursor?: unknown; setAside?: unknown } | null;
  if (!Array.isArray(body?.messages)) throw new TypeError('The messages response is not valid.');
  return {
    messages: body.messages.filter(isMessage),
    nextCursor:
      typeof body.nextCursor === 'string' && body.nextCursor !== '' ? body.nextCursor : null,
    setAside: Array.isArray(body.setAside)
      ? body.setAside.filter((id): id is string => typeof id === 'string')
      : [],
  };
}

/** What removing a request from the list does, as the server will decide it. */
export type RequestRemoval = 'withdraw' | 'stop' | 'remove';

/**
 * An open request is withdrawn, a plan that is going on is stopped, and a request that is over is
 * only removed. The server reads the state again, so this only chooses the words of the question.
 */
export function requestRemoval(message: Message): RequestRemoval {
  if (message.plan?.state === 'planning') return 'stop';
  if (!message.plan && message.turn === 'ai') return 'withdraw';
  return 'remove';
}
