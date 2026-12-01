import { describe, expect, it } from 'vitest';
import { isEpicComplete } from './epicComplete';

const counts = (over: Partial<Record<string, number>>) => ({
  todo: 0,
  doing: 0,
  done: 0,
  archived: 0,
  total: 0,
  ...over,
});

describe('isEpicComplete', () => {
  it('is complete when every card is Done or archived', () => {
    expect(isEpicComplete(counts({ done: 3, archived: 1, total: 4 }))).toBe(true);
    expect(isEpicComplete(counts({ archived: 2, total: 2 }))).toBe(true);
  });

  it('is open while a card is in the Backlog, Todo, or Doing', () => {
    expect(isEpicComplete(counts({ done: 3, todo: 1, total: 4 }))).toBe(false);
    expect(isEpicComplete(counts({ done: 3, doing: 1, total: 4 }))).toBe(false);
    expect(isEpicComplete(counts({ done: 3, backlog: 1, total: 4 }))).toBe(false);
  });

  it('is open with no cards or no counts', () => {
    expect(isEpicComplete(counts({}))).toBe(false);
    expect(isEpicComplete(undefined)).toBe(false);
  });
});
