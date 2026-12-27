import { useEffect, useState } from 'react';
import { fetchLampSessions, openLampStream } from '../api';
import type { LampSession } from '../model';
import { type LampConnection, LampBoard, type LampScreenVariant } from './LampBoard';

/** How often the times on the cards move on. */
const TICK_MS = 1000;

/**
 * The Lamp screen: the board's sessions, read once and then followed through the live feed. The
 * times on the cards follow the server's clock.
 */
export function LampScreen({ variant }: { variant: LampScreenVariant }) {
  const [sessions, setSessions] = useState<LampSession[]>([]);
  const [offset, setOffset] = useState(0);
  const [connection, setConnection] = useState<LampConnection>('connecting');
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const controller = new AbortController();
    let streamed = false;
    const take = (snapshot: { now: number; sessions: LampSession[] }) => {
      setSessions(snapshot.sessions);
      if (snapshot.now > 0) setOffset(snapshot.now - Date.now());
      setNow(Date.now());
    };
    fetchLampSessions(controller.signal)
      .then((snapshot) => {
        if (!streamed) take(snapshot);
      })
      .catch(() => {
        if (!controller.signal.aborted && !streamed) setConnection('offline');
      });
    const close = openLampStream({
      onBoard: (snapshot) => {
        streamed = true;
        setConnection('live');
        take(snapshot);
      },
      onOpen: () => setConnection('live'),
      onError: () => setConnection('offline'),
    });
    return () => {
      controller.abort();
      close();
    };
  }, []);

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), TICK_MS);
    return () => clearInterval(timer);
  }, []);

  return (
    <LampBoard sessions={sessions} now={now + offset} variant={variant} connection={connection} />
  );
}
