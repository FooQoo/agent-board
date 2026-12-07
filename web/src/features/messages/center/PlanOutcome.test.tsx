import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import type { Message } from '@/shared/data/api/contracts';
import { PlanOutcome } from './PlanOutcome';
import { countMessages, parseMessageDetail } from './model/messages';
import { planningOf } from './model/requestPlan';

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const plan = (extra: Record<string, unknown>) =>
  planningOf({ state: 'done', endedAt: '2026-11-30T09:00:00Z', cards: [], ...extra });

describe('planningOf', () => {
  it('reads the state, the cards, the epic and the failure', () => {
    expect(plan({ cards: [5, 6], epicId: 'LOGIN-2' })).toEqual({
      state: 'done',
      endedAt: '2026-11-30T09:00:00Z',
      cards: [5, 6],
      epicId: 'LOGIN-2',
      failure: null,
    });
    expect(plan({ state: 'failed', failure: 'stopped' })?.failure).toBe('stopped');
  });

  it('reads an awaiting plan and the questions the session asked', () => {
    const value = planningOf(
      { state: 'awaiting', endedAt: '2026-11-30T09:00:00Z', cards: [], failure: null },
      {
        questions: [
          { id: 'Q-9', status: 'open' },
          { id: 'Q-8', status: 'weird' },
        ],
      },
    );
    expect(value?.state).toBe('awaiting');
    expect(value?.questions).toEqual([{ id: 'Q-9', status: 'open' }]);
  });

  it('is null for a request that is not planned or a state it does not know', () => {
    expect(planningOf(undefined)).toBeNull();
    expect(planningOf({ state: 'queued' })).toBeNull();
  });

  it('is read from the request of the message route', () => {
    const detail = parseMessageDetail({
      request: {
        id: 'Q-3',
        body: 'Plan this',
        status: 'accepted',
        plan: { state: 'planning', endedAt: null, cards: [], epicId: null, failure: null },
      },
    });
    expect(detail.planning?.state).toBe('planning');
  });
});

describe('PlanOutcome', () => {
  const render_ = (extra: Record<string, unknown>, onResend?: () => void) => {
    const value = plan(extra);
    if (!value) throw new Error('no plan');
    return render(
      <PlanOutcome plan={value} projectId={PROJECT} busy={false} onResend={onResend} />,
    );
  };

  it('says the session is working and offers nothing to press', () => {
    render_({ state: 'planning', endedAt: null });
    expect(screen.getByText(/A planning session is working on this request/)).toBeTruthy();
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('shows an awaiting plan as awaiting an answer, not failed, with a way to the open question', () => {
    const onOpenQuestion = vi.fn();
    const value = planningOf(
      { state: 'awaiting', endedAt: '2026-11-30T09:00:00Z', cards: [], failure: null },
      {
        questions: [
          { id: 'Q-9', status: 'open' },
          { id: 'Q-7', status: 'answered' },
        ],
      },
    );
    if (!value) throw new Error('no plan');
    render(
      <PlanOutcome
        plan={value}
        projectId={PROJECT}
        busy={false}
        reason="stalled"
        onOpenQuestion={onOpenQuestion}
        onResend={() => {}}
      />,
    );
    expect(screen.getByText('Awaiting answer')).toBeTruthy();
    expect(screen.queryByText('Not planned')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Send again' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'Open question Q-7' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Open question Q-9' }));
    expect(onOpenQuestion).toHaveBeenCalledWith('Q-9');
  });

  it('links each card the plan made', () => {
    render_({ cards: [12] });
    expect(screen.getByText('The plan made 1 card.')).toBeTruthy();
    const link = screen.getByRole('link', { name: 'Open card #12' });
    expect(link.getAttribute('href')).toBe(`?project=${PROJECT}&task=12&tab=history`);
  });

  it('names the epic and says why the cards wait in Backlog', () => {
    render_({ cards: [12, 13, 14], epicId: 'LOGIN-2' });
    expect(screen.getByText('The plan made epic LOGIN-2 with 3 cards.')).toBeTruthy();
    expect(screen.getAllByRole('link')).toHaveLength(3);
    expect(screen.getByText(/wait in Backlog/)).toBeTruthy();
  });

  it('shows why a plan failed and sends the request again', () => {
    const onResend = vi.fn();
    render_({ state: 'failed', failure: 'empty' }, onResend);
    expect(screen.getByText('The planning session ended without making a card.')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'Send again' }));
    expect(onResend).toHaveBeenCalledOnce();
  });

  it('offers no resend where the screen cannot send', () => {
    render_({ state: 'failed', failure: 'error' });
    expect(screen.queryByRole('button')).toBeNull();
  });
});

describe('countMessages', () => {
  it('does not count a request that is being planned as waiting to be picked up', () => {
    const request = (id: string, withPlan: boolean): Message => ({
      id,
      type: 'request',
      from: 'human',
      to: 'ai',
      turn: 'ai',
      title: 'x',
      createdAt: '2026-11-30T09:00:00Z',
      tasks: [],
      epicId: null,
      ...(withPlan
        ? { plan: { state: 'planning', endedAt: null, cards: [], epicId: null, failure: null } }
        : {}),
    });
    expect(countMessages([request('Q-1', false), request('Q-2', true)]).fromYou).toBe(1);
  });
});
