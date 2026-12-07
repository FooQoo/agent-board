// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { cardStatusOf, showsRunState } from '../src/shared/model/cardStatus';
import type { RunStateInfo } from '../src/shared/model/types';
import { compareInLane, groupByLane, isLane, LANES } from '../src/shared/model/lanes';
import { makeTask } from './fixtures';

const queued: RunStateInfo = {
  state: 'idle',
  reason: 'slot_wait',
  since: null,
  retryAt: null,
  startable: false,
  source: 'scheduler',
};

describe('cardStatusOf', () => {
  it('shows the run state of an AI card in Doing', () => {
    for (const agentStatus of ['idle', 'running', 'paused'] as const) {
      expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'doing', agentStatus }))).toEqual({
        shows: 'run',
        value: agentStatus,
        labelKey: `runState.${agentStatus}`,
      });
    }
  });

  it('shows that a card waits for an answer, in any lane and whoever owns it', () => {
    for (const taskStatus of LANES) {
      for (const assignee of ['ai', 'human'] as const) {
        const status = cardStatusOf(
          makeTask({ id: 1, taskStatus, assignee, agentStatus: 'running', awaitingAnswer: true }),
        );
        expect(status).toEqual({
          shows: 'awaitingAnswer',
          value: 'awaitingAnswer',
          labelKey: 'runState.awaitingAnswer',
        });
      }
    }
  });

  it('shows the lane of every other card', () => {
    expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'todo' })).labelKey).toBe('column.todo');
    expect(cardStatusOf(makeTask({ id: 1, taskStatus: 'done' })).labelKey).toBe('column.done');
    const human = makeTask({ id: 1, taskStatus: 'doing', assignee: 'human' });
    expect(cardStatusOf(human)).toEqual({
      shows: 'lane',
      value: 'doing',
      labelKey: 'column.doing',
    });
    expect(showsRunState(human)).toBe(false);
  });

  it('shows why a queued AI card in Todo waits', () => {
    const status = cardStatusOf(makeTask({ id: 1, taskStatus: 'todo', runState: queued }));
    expect(status).toMatchObject({ shows: 'run', value: 'idle', reason: queued });
    // A reason that says nothing a card does not keeps the lane.
    const plain = cardStatusOf(
      makeTask({ id: 1, taskStatus: 'todo', runState: { ...queued, reason: 'not_run' } }),
    );
    expect(plain.shows).toBe('lane');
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
