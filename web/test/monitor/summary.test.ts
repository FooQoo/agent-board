// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { monitorTasksOf } from '../../src/pages/monitor/model/summary';
import { summaryOf } from '../../src/shared/data/core/test-support';

const PROJECT = 'a'.repeat(32);

describe('monitorTasksOf', () => {
  it('turns each Summary task into a card of the project, without any body or history', () => {
    const summary = summaryOf([{ id: 3, document: 'd', history: 'h' }], 'sv', PROJECT, [
      { id: 'EP-1', document: 'e' },
    ]);
    const [task] = summary.tasks;
    if (!task) throw new Error('fixture');
    Object.assign(task, {
      title: 'Third',
      taskStatus: 'doing',
      awaitingAnswer: true,
      pendingRequestId: 'r1',
      pendingReason: 'Which one?',
      pendingChoices: [{ id: 'a', label: 'A' }],
      epicId: 'EP-1',
      acceptance: { done: 1, total: 3 },
      taskStatusChangedAt: '2026-02-01T00:00:00Z',
    });
    const [item] = monitorTasksOf(summary);
    expect(item).toMatchObject({ projectId: PROJECT, projectName: PROJECT });
    expect(item?.task).toMatchObject({
      id: 3,
      title: 'Third',
      taskStatus: 'doing',
      awaitingAnswer: true,
      pendingRequestId: 'r1',
      pendingReason: 'Which one?',
      pendingChoices: [{ id: 'a', label: 'A' }],
      epic: { id: 'EP-1', name: 'EP-1', color: '#112233' },
      acceptanceError: false,
      // The real creation time, not the time the card entered its lane.
      createdAt: '2026-01-01T00:00:00Z',
    });
    expect('body' in (item?.task ?? {})).toBe(false);
    expect('history' in (item?.task ?? {})).toBe(false);
  });

  it('keeps what the server judges: the condition read error, the order wait, and the way back', () => {
    const summary = summaryOf(
      [
        { id: 1, document: 'd', history: 'h' },
        { id: 2, document: 'd', history: 'h' },
      ],
      'sv',
      PROJECT,
    );
    const [first, second] = summary.tasks;
    if (!first || !second) throw new Error('fixture');
    Object.assign(first, { acceptanceError: true, canReturnToBacklog: false });
    Object.assign(second, { waitingFor: 1 });
    const [one, two] = monitorTasksOf(summary);
    expect(one?.task).toMatchObject({ acceptanceError: true, canReturnToBacklog: false });
    expect(one?.task.waitingFor).toBeUndefined();
    expect(two?.task).toMatchObject({ waitingFor: 1, canReturnToBacklog: true });
  });

  it('carries the acceptance count so the card shows its progress', () => {
    const summary = summaryOf([{ id: 1, document: 'd', history: 'h' }], 'sv', PROJECT);
    const [task] = summary.tasks;
    if (!task) throw new Error('fixture');
    task.acceptance = { done: 2, total: 5 };
    const [item] = monitorTasksOf(summary);
    expect(item?.task.acceptance).toEqual({ done: 2, total: 5 });
  });

  it('keeps an epic the Summary does not list as a plain reference rather than dropping it', () => {
    const summary = summaryOf([{ id: 1, document: 'd', history: 'h' }], 'sv', PROJECT);
    const [task] = summary.tasks;
    if (!task) throw new Error('fixture');
    task.epicId = 'GONE-1';
    const [item] = monitorTasksOf(summary);
    expect(item?.task.epic).toMatchObject({ id: 'GONE-1', name: 'GONE-1' });
  });

  it('keeps the creation time the server sent, apart from the lane change time', () => {
    const summary = summaryOf([{ id: 1, document: 'd', history: 'h' }], 'sv', PROJECT);
    const [task] = summary.tasks;
    if (!task) throw new Error('fixture');
    task.taskStatusChangedAt = '2026-03-04T05:06:07Z';
    const [item] = monitorTasksOf(summary);
    expect(item?.task.createdAt).toBe('2026-01-01T00:00:00Z');
    expect(item?.task.taskStatusChangedAt).toBe('2026-03-04T05:06:07Z');
  });
});
