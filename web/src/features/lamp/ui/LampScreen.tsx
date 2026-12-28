import { useEffect, useState } from 'react';
import { fetchLampSessions, openLampStream } from '../api';
import type { LampSession } from '../model';
import { LampBoard, type LampScreenVariant } from './LampBoard';

/** How often the times on the cards move on. */
const TICK_MS = 1000;

/**
 * The Lamp screen: the board's sessions, read once and then followed through the live feed. The
 * times on the cards follow the server's clock.
 */
export function LampScreen({
  variant,
  project,
}: {
  variant: LampScreenVariant;
  /** The board project on screen: its chats come first. */
  project?: string | null;
}) {
  const [sessions, setSessions] = useState<LampSession[]>([]);
  const [offset, setOffset] = useState(0);
  const [loaded, setLoaded] = useState(false);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    const controller = new AbortController();
    let streamed = false;
    const take = (snapshot: { now: number; sessions: LampSession[] }) => {
      setSessions(snapshot.sessions);
      if (snapshot.now > 0) setOffset(snapshot.now - Date.now());
      setNow(Date.now());
      setLoaded(true);
    };
    fetchLampSessions(controller.signal)
      .then((snapshot) => {
        if (!streamed) take(snapshot);
      })
      // The board's connection status says when the server cannot be reached.
      .catch(() => {});
    const close = openLampStream({
      onBoard: (snapshot) => {
        streamed = true;
        take(snapshot);
      },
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
    <LampBoard
      sessions={sessions}
      now={now + offset}
      variant={variant}
      loaded={loaded}
      project={project}
    />
  );
}
