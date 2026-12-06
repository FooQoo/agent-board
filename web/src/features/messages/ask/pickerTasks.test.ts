import { describe, expect, it } from 'vitest';
import {
  cardStateOf,
  firstOpenQuestionId,
  isPickable,
  matchesPickerQuery,
  orderPickerTasks,
  type PickerTask,
} from './pickerTasks';

const task = (id: number, taskStatus: PickerTask['taskStatus'], at = ''): PickerTask => ({
  id,
  title: 'Login',
  taskStatus,
  taskStatusChangedAt: at,
});

describe('orderPickerTasks', () => {
  it('lists doing, then todo, then done, newest move first', () => {
    const ordered = orderPickerTasks([
      task(1, 'done', '2026-01-01'),
      task(2, 'todo', '2026-01-01'),
      task(3, 'doing', '2026-01-01'),
      task(4, 'doing', '2026-02-01'),
    ]);
    expect(ordered.map((entry) => entry.id)).toEqual([4, 3, 2, 1]);
  });
});

describe('orderPickerTasks with the Backlog', () => {
  it('lists the Backlog after Todo and before Done', () => {
    const ordered = orderPickerTasks([
      task(1, 'done', '2026-03-01'),
      task(2, 'backlog', '2026-03-01'),
      task(3, 'todo', '2026-01-01'),
      task(4, 'doing', '2026-01-01'),
    ]);
    expect(ordered.map((entry) => entry.id)).toEqual([4, 3, 2, 1]);
  });
});

describe('matchesPickerQuery', () => {
  it('matches everything for an empty query', () => {
    expect(matchesPickerQuery(task(1, 'todo'), '  ')).toBe(true);
  });

  it('matches the start of the number, with or without #', () => {
    expect(matchesPickerQuery(task(552, 'todo'), '55')).toBe(true);
    expect(matchesPickerQuery(task(552, 'todo'), '#552')).toBe(true);
    expect(matchesPickerQuery(task(552, 'todo'), '52')).toBe(false);
  });

  it('matches the title without regard to case', () => {
    expect(matchesPickerQuery(task(9, 'todo'), 'login')).toBe(true);
    expect(matchesPickerQuery(task(9, 'todo'), 'logout')).toBe(false);
  });
});

describe('cardStateOf', () => {
  const doing = (extra: Partial<PickerTask>): PickerTask => ({
    ...task(1, 'doing'),
    ...extra,
  });

  it('shows the lane for Backlog, Todo and Done', () => {
    expect(cardStateOf(task(1, 'backlog'))).toBe('backlog');
    expect(cardStateOf(task(1, 'todo'))).toBe('todo');
    expect(cardStateOf(task(1, 'done'))).toBe('done');
  });

  it('shows only the agent status for a Doing card', () => {
    expect(cardStateOf(doing({ agentStatus: 'running' }))).toBe('running');
    expect(cardStateOf(doing({ agentStatus: 'paused' }))).toBe('paused');
    expect(cardStateOf(doing({ agentStatus: 'idle' }))).toBe('idle');
    expect(cardStateOf(doing({}))).toBe('idle');
  });

  it('puts an open question over the run state', () => {
    expect(cardStateOf(doing({ agentStatus: 'paused', awaitingAnswer: true }))).toBe(
      'awaitingAnswer',
    );
  });

  it('puts an open question over the lane too, as the server routes the request', () => {
    expect(cardStateOf({ ...task(1, 'todo'), awaitingAnswer: true })).toBe('awaitingAnswer');
    expect(cardStateOf({ ...task(1, 'backlog'), awaitingAnswer: true })).toBe('awaitingAnswer');
  });

  it('lists a Done card but does not let it be picked', () => {
    expect(isPickable(task(1, 'done'))).toBe(false);
    expect(isPickable(task(1, 'doing'))).toBe(true);
  });
});

describe('firstOpenQuestionId', () => {
  it('picks the lowest question number, as the server does', () => {
    expect(firstOpenQuestionId({ ...task(1, 'doing'), openQuestionIds: ['Q-12', 'Q-9'] })).toBe(
      'Q-9',
    );
    expect(firstOpenQuestionId(task(1, 'doing'))).toBeNull();
  });
});
