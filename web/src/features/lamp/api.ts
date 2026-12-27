// The Lamp board from the board's server: the board once, then its live feed.

import { getJson } from '@/shared/api/http';
import { type LampSnapshot, parseSnapshot } from './model';

const SESSIONS_URL = '/api/lamp/sessions';
const STREAM_URL = '/api/lamp/stream';

export async function fetchLampSessions(signal?: AbortSignal): Promise<LampSnapshot> {
  return parseSnapshot(await getJson(SESSIONS_URL, { signal }));
}

export interface LampFeedHandlers {
  onBoard: (snapshot: LampSnapshot) => void;
  onOpen: () => void;
  onError: () => void;
}

/** Opens the live feed: the whole board on connecting and after each change. Returns its closer. */
export function openLampStream(handlers: LampFeedHandlers): () => void {
  const source = new EventSource(STREAM_URL);
  source.onopen = () => handlers.onOpen();
  source.onmessage = (event: MessageEvent) => {
    try {
      handlers.onBoard(parseSnapshot(JSON.parse(String(event.data))));
    } catch {
      // A message that cannot be read is skipped; the next one carries the whole board.
    }
  };
  source.onerror = () => handlers.onError();
  return () => source.close();
}
