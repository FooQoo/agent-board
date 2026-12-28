import { describe, expect, it } from 'vitest';
import { BOARD } from './fixtures';
import { hide, isHidden } from './hidden';
import { type LampSession, sessionKey } from './model';

const [first, second] = BOARD.sessions as [LampSession, LampSession, ...LampSession[]];

describe('hidden cards', () => {
  it('hides a card until its chat changes state', () => {
    const hidden = hide({}, BOARD.sessions, sessionKey(first));
    expect(isHidden(hidden, first)).toBe(true);
    expect(isHidden(hidden, second)).toBe(false);
    // The chat moved on: the card comes back.
    expect(isHidden(hidden, { ...first, since: first.since + 1 })).toBe(false);
    expect(isHidden(hidden, { ...first, state: first.state === 'done' ? 'waiting' : 'done' })).toBe(
      false,
    );
  });

  it('keeps only the entries that still hide a card', () => {
    const before = hide({}, BOARD.sessions, sessionKey(first));
    const moved = BOARD.sessions.map((s) => (s === first ? { ...s, since: s.since + 1 } : s));
    const after = hide(before, moved, sessionKey(second));
    expect(Object.keys(after)).toEqual([sessionKey(second)]);
  });
});
