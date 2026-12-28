import { useCallback, useState } from 'react';
import { type LampSession, sessionKey } from './model';

/**
 * Cards a person hid on this device, by session, with the state they were hidden in. A card
 * stays hidden only until its chat's state changes, so a chat that needs the person always comes
 * back. Nothing of it goes to the server.
 */
export type HiddenCards = Record<string, string>;

const STORAGE_KEY = 'agboard.lamp.hidden';

/** What a card looked like when it was hidden: its state and since when. */
const stampOf = (s: LampSession): string => `${s.state}@${s.since}`;

export const isHidden = (hidden: HiddenCards, s: LampSession): boolean =>
  hidden[sessionKey(s)] === stampOf(s);

/** Hides one card and drops every entry that no longer hides a card. */
export function hide(hidden: HiddenCards, sessions: LampSession[], key: string): HiddenCards {
  return Object.fromEntries(
    sessions
      .filter((s) => isHidden(hidden, s) || sessionKey(s) === key)
      .map((s) => [sessionKey(s), stampOf(s)]),
  );
}

function read(): HiddenCards {
  try {
    const value: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '{}');
    if (!value || typeof value !== 'object' || Array.isArray(value)) return {};
    return Object.fromEntries(
      Object.entries(value).filter(
        (entry): entry is [string, string] => typeof entry[1] === 'string',
      ),
    );
  } catch {
    return {};
  }
}

function write(hidden: HiddenCards) {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(hidden));
  } catch {
    // Storage is off: the cards stay hidden until the page reloads.
  }
}

/** The cards hidden on this device, kept in local storage. */
export function useHiddenCards(sessions: LampSession[]) {
  const [hidden, setHidden] = useState<HiddenCards>(read);
  const change = useCallback((next: (old: HiddenCards) => HiddenCards) => {
    setHidden((old) => {
      const value = next(old);
      write(value);
      return value;
    });
  }, []);
  const visible = sessions.filter((s) => !isHidden(hidden, s));
  return {
    visible,
    hiddenCount: sessions.length - visible.length,
    hideCard: (key: string) => change((old) => hide(old, sessions, key)),
    showAll: () => change(() => ({})),
  };
}
