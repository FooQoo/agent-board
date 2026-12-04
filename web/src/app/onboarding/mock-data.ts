import type { Project, ProjectId, Task } from '../../shared/api/contracts';

/** Sample data in the shape the board reads. The guide's samples are real cards, so the defaults match the product's. */
/** A fixed time, so the cards read the same on every run: 10/22 08:15, as the approved mock shows. */
const RECENT_ISO = new Date(2026, 9, 22, 8, 15).toISOString();

export function sampleProject(overrides: { name: string }): Project {
  return {
    id: 'project-onboarding-mock' as ProjectId,
    name: overrides.name,
    createdAt: RECENT_ISO,
  } as Project;
}

export function sampleTask(overrides: Partial<Task> & Pick<Task, 'id'>): Task {
  return {
    title: `Sample task ${overrides.id}`,
    description: '',
    body: '',
    acceptance: [],
    acceptanceError: false,
    assignee: 'ai',
    taskStatus: 'todo',
    taskStatusChangedAt: RECENT_ISO,
    position: 1,
    agentStatus: 'idle',
    awaitingAnswer: false,
    pendingReason: null,
    pendingRequestId: null,
    pendingChoices: [],
    epic: null,
    createdAt: RECENT_ISO,
    updatedAt: RECENT_ISO,
    agentStatusChangedAt: RECENT_ISO,
    draft: null,
    history: [{ at: RECENT_ISO, reason: 'Created task in Todo.' }],
    attachments: [],
    ...overrides,
  };
}

export const SAMPLE_PROJECT = sampleProject({ name: 'agent-board' });
/** Recent enough that the cards show "just now", as in the approved mock. */
export const RECENT = RECENT_ISO;
