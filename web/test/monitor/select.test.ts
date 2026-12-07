// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { PROJECT_A, PROJECT_B, makeTask } from '../fixtures';
import { selectMonitorTasks } from '../../src/features/tasks/lanes/select';
import type { MonitorTask } from '../../src/pages/monitor/contracts';

const item = (
  projectId: string,
  id: number,
  taskStatus: 'todo' | 'doing' | 'done',
  agentStatus: 'idle' | 'running' | 'waiting',
): MonitorTask => ({
  projectId,
  projectName: projectId === PROJECT_A.id ? PROJECT_A.name : PROJECT_B.name,
  task: makeTask({
    id,
    taskStatus,
    agentStatus: agentStatus === 'waiting' ? 'paused' : agentStatus,
    awaitingAnswer: agentStatus === 'waiting',
    draft: 'human',
  }),
});

describe('selectMonitorCards', () => {
  it('groups each draft, human and AI task once by lane, including all Doing run states', () => {
    const human = item(PROJECT_A.id, 6, 'todo', 'idle');
    human.task.assignee = 'human';
    const humanDoing = item(PROJECT_A.id, 8, 'doing', 'idle');
    humanDoing.task.assignee = 'human';
    const humanDone = item(PROJECT_A.id, 9, 'done', 'idle');
    humanDone.task.assignee = 'human';
    const result = selectMonitorTasks([
      item(PROJECT_A.id, 1, 'todo', 'idle'),
      item(PROJECT_A.id, 2, 'doing', 'running'),
      item(PROJECT_A.id, 3, 'done', 'running'),
      item(PROJECT_A.id, 4, 'doing', 'idle'),
      item(PROJECT_A.id, 5, 'doing', 'waiting'),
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
