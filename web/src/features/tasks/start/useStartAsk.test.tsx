import { act, cleanup, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { ProjectId, TaskSummary } from '../../../shared/api/contracts';
import { shouldOfferStart, useStartAsk } from './useStartAsk';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const project = 'p1' as ProjectId;
const task = (patch: Partial<TaskSummary> = {}) =>
  ({
    id: 7,
    title: 'Plan',
    assignee: 'ai',
    assignedAgent: { id: 'A-2', name: 'Coder' },
    taskStatus: 'todo',
    draft: null,
    ...patch,
  }) as unknown as TaskSummary;

const agent = (tool: 'codex' | null) => ({
  id: 'A-2',
  name: 'Coder',
  roles: { planning: false, execution: true },
  tool,
  maxSessions: 3,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
});

interface Options {
  tool?: 'codex' | null;
  state?: string;
  refusal?: string;
}

/** Answers the agents, the run state, and the start; returns the fetch stub. */
function stub({ tool = 'codex', state = 'none', refusal }: Options = {}) {
  const fetcher = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    if (url.endsWith('/agents')) return Response.json({ agents: [agent(tool)] });
    if (init?.method === 'POST') {
      return refusal === undefined
        ? Response.json({ ok: true })
        : Response.json({ error: refusal }, { status: 409 });
    }
    return Response.json({ state });
  });
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

const posts = (fetcher: ReturnType<typeof stub>) =>
  fetcher.mock.calls.filter(([, init]) => init?.method === 'POST');

describe('useStartAsk', () => {
  it('asks for a runnable card and starts nothing until Yes', async () => {
    const fetcher = stub();
    const { result } = renderHook(() => useStartAsk(project, [task()], vi.fn()));
    act(() => result.current.offer(7));
    await waitFor(() => expect(result.current.asking?.id).toBe(7));
    expect(posts(fetcher)).toHaveLength(0);
    act(() => result.current.yes());
    await waitFor(() => expect(result.current.asking).toBeNull());
    expect(posts(fetcher)).toHaveLength(1);
    expect(String(posts(fetcher)[0]?.[0])).toBe('/api/projects/p1/tasks/7/run');
  });

  it('No closes the question and starts nothing', async () => {
    const fetcher = stub();
    const { result } = renderHook(() => useStartAsk(project, [task()], vi.fn()));
    act(() => result.current.offer(7));
    await waitFor(() => expect(result.current.asking).not.toBeNull());
    act(() => result.current.no());
    expect(result.current.asking).toBeNull();
    expect(posts(fetcher)).toHaveLength(0);
  });

  it('shows the refusal of the start as a notice', async () => {
    stub({ refusal: 'The workspace is reserved' });
    const { result } = renderHook(() => useStartAsk(project, [task()], vi.fn()));
    act(() => result.current.offer(7));
    await waitFor(() => expect(result.current.asking).not.toBeNull());
    act(() => result.current.yes());
    await waitFor(() => expect(result.current.notice).toBe('The workspace is reserved'));
  });

  it.each<[string, TaskSummary, Options]>([
    ['an agent with no tool', task(), { tool: null }],
    ['queued work', task(), { state: 'queued' }],
    ['running work', task(), { state: 'running' }],
    ['a draft', task({ draft: 'human' }), {}],
    ['a human card', task({ assignee: 'human' }), {}],
    ['no agent', task({ assignedAgent: undefined }), {}],
  ])('asks nothing for %s', async (_name, card, options) => {
    const fetcher = stub(options);
    const { result } = renderHook(() => useStartAsk(project, [card], vi.fn()));
    act(() => result.current.offer(7));
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(result.current.asking).toBeNull();
    expect(posts(fetcher)).toHaveLength(0);
  });
});

describe('shouldOfferStart', () => {
  it('asks only for moves that make a card ready to run', () => {
    expect(shouldOfferStart('backlog', 'todo')).toBe(true);
    expect(shouldOfferStart('backlog', 'doing')).toBe(true);
    expect(shouldOfferStart('todo', 'doing')).toBe(true);
    expect(shouldOfferStart('done', 'doing')).toBe(true);
  });

  it('never asks when a card moves back to Todo or Backlog', () => {
    expect(shouldOfferStart('doing', 'todo')).toBe(false);
    expect(shouldOfferStart('done', 'todo')).toBe(false);
    expect(shouldOfferStart('todo', 'backlog')).toBe(false);
  });
});
