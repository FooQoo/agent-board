import { describe, expect, it } from 'vitest';
import type { TaskSummary } from '../../../shared/api/contracts';
import { waitingForByTask } from './waitingFor';

const card = (id: number, taskStatus: string, epic: string | null = 'E'): TaskSummary =>
  ({
    id,
    position: id,
    taskStatus,
    epic: epic === null ? null : { id: epic, name: epic, color: '#000000' },
  }) as unknown as TaskSummary;

describe('waitingForByTask', () => {
  const epic = { id: 'E', waves: [[1, 2], [3], [4]] };

  it('names the first unfinished card of the waves before a Todo card', () => {
    const tasks = [card(1, 'doing'), card(2, 'todo'), card(3, 'todo'), card(4, 'todo')];
    expect([...waitingForByTask(tasks, [epic])]).toEqual([
      [3, 1],
      [4, 1],
    ]);
  });

  it('clears once every earlier card is done', () => {
    const tasks = [card(1, 'done'), card(2, 'done'), card(3, 'todo'), card(4, 'todo')];
    expect([...waitingForByTask(tasks, [epic])]).toEqual([[4, 3]]);
    const all = [card(1, 'done'), card(2, 'done'), card(3, 'done'), card(4, 'todo')];
    expect(waitingForByTask(all, [epic]).size).toBe(0);
  });

  it('puts the cards no wave names after the waves, in board order, and ignores other epics', () => {
    const tasks = [card(1, 'todo'), card(5, 'todo'), card(6, 'todo'), card(9, 'todo', null)];
    const result = waitingForByTask(tasks, [{ id: 'E', waves: [[1]] }]);
    expect([...result]).toEqual([
      [5, 1],
      [6, 1],
    ]);
  });

  it('keeps no order for the cards of the BUG and ENHANCEMENT epics', () => {
    for (const id of ['BUG', 'ENHANCEMENT']) {
      const tasks = [card(1, 'todo', id), card(2, 'todo', id), card(3, 'todo', id)];
      expect(waitingForByTask(tasks, [{ id, waves: [[1], [2]] }]).size).toBe(0);
    }
  });

  it('ignores the order when the waves cannot be read', () => {
    const tasks = [card(1, 'todo'), card(2, 'todo')];
    const result = waitingForByTask(tasks, [{ id: 'E', waves: [[2], [1]], wavesError: true }]);
    expect([...result]).toEqual([[2, 1]]);
  });
});
