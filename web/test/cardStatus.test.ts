// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { cardStatusOf } from '../src/shared/model/cardStatus';
import { compareInLane, groupByLane, isLane, LANES } from '../src/shared/model/lanes';
import { makeTask } from './fixtures';

describe('cardStatusOf', () => {
  it('shows the lane of every card, whoever owns it', () => {
    expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'todo' })).labelKey).toBe('column.todo');
    expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'done' })).labelKey).toBe('column.done');
    expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'doing' }))).toEqual({
      value: 'doing',
      labelKey: 'column.doing',
    });
    const human = makeTask({ id: 1, taskStatus: 'doing', assignee: 'human' });
    expect(cardStatusOf(human)).toEqual({ value: 'doing', labelKey: 'column.doing' });
  });
});

describe('lanes', () => {
  it('names the four lanes in board order', () => {
    expect(LANES).toEqual(['backlog', 'todo', 'doing', 'done']);
    expect(isLane('doing')).toBe(true);
    expect(isLane('archived')).toBe(false);
  });

  it('orders every lane by position, and Done newest first', () => {
    const cards = [
      makeTask({ id: 1, taskStatus: 'backlog', position: 2 }),
      makeTask({ id: 2, taskStatus: 'backlog', position: 1 }),
      makeTask({ id: 3, taskStatus: 'todo', position: 5 }),
      makeTask({ id: 4, taskStatus: 'todo', position: 5 }),
      makeTask({ id: 5, taskStatus: 'done', position: 1 }),
      makeTask({ id: 6, taskStatus: 'done', position: 2 }),
    ];
    const lanes = groupByLane(
      cards,
      (task) => task.taskStatus,
      (task) => task,
    );
    const ids = (lane: keyof typeof lanes) => lanes[lane].map((task) => task.id);
    expect(ids('backlog')).toEqual([2, 1]);
    expect(ids('todo')).toEqual([3, 4]);
    expect(ids('doing')).toEqual([]);
    expect(ids('done')).toEqual([6, 5]);
    expect(compareInLane('done', { id: 1, position: 1 }, { id: 2, position: 1 })).toBeGreaterThan(
      0,
    );
  });
});
