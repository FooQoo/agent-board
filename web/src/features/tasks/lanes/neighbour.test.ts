import { describe, expect, it } from 'vitest';
import { laneIndex, neighbourLane } from './neighbour';

describe('lane order', () => {
  it('finds the neighbour of a lane, and none past the ends', () => {
    expect(laneIndex('doing')).toBe(2);
    expect(neighbourLane('todo', 1)).toBe('doing');
    expect(neighbourLane('doing', -1)).toBe('todo');
    expect(neighbourLane('done', 1)).toBeNull();
    expect(neighbourLane('backlog', -1)).toBeNull();
    expect(neighbourLane('todo', -1)).toBe('backlog');
  });
});
