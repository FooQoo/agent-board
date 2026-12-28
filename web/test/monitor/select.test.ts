// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { PROJECT_A, PROJECT_B, makeTask } from '../fixtures';
import { selectMonitorTasks } from '../../src/features/tasks/lanes/select';
import type { MonitorTask } from '../../src/pages/monitor/contracts';

const item = (
  projectId: string,
  id: number,
  taskStatus: 'todo' | 'doing' | 'done',
): MonitorTask => ({
  projectId,
  projectName: projectId === PROJECT_A.id ? PROJECT_A.name : PROJECT_B.name,
  task: makeTask({
    id,
    taskStatus,
    draft: 'human',
  }),
});

describe('selectMonitorCards', () => {
  it('groups each draft, human and AI task once by lane, including every Doing card', () => {
    const human = item(PROJECT_A.id, 6, 'todo');
    human.task.assignee = 'human';
    const humanDoing = item(PROJECT_A.id, 8, 'doing');
    humanDoing.task.assignee = 'human';
    const humanDone = item(PROJECT_A.id, 9, 'done');
    humanDone.task.assignee = 'human';
    const result = selectMonitorTasks([
      item(PROJECT_A.id, 1, 'todo'),
      item(PROJECT_A.id, 2, 'doing'),
      item(PROJECT_A.id, 3, 'done'),
      item(PROJECT_A.id, 4, 'doing'),
      item(PROJECT_A.id, 5, 'doing'),
      human,
      humanDoing,
      humanDone,
    ]);
    expect(result.todo.map(({ task }) => task.id)).toEqual([1, 6]);
    expect(result.doing.map(({ task }) => task.id)).toEqual([2, 4, 5, 8]);
    // Done lists the newest first: at the same position, the higher ID.
    expect(result.done.map(({ task }) => task.id)).toEqual([9, 3]);
  });
});
