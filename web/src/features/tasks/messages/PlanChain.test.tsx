import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import '@/shared/i18n';
import { PlanChain } from './MessageDetailParts';
import { parseRequestPlan } from './model/requestPlan';

const wire = (extra: Record<string, unknown>) => ({
  implement: true,
  state: 'ended',
  created: { epics: [], tasks: [{ id: 812, title: 'Write hello', taskStatus: 'todo' }] },
  followUp: null,
  implementation: null,
  ...extra,
});

describe('the progress of a request that goes on to implementation', () => {
  it('reads nothing for a request that only planned', () => {
    expect(parseRequestPlan(undefined)).toBeNull();
    expect(parseRequestPlan({ implement: false, state: 'ended' })).toBeNull();
  });

  it('shows the plan, the card, and the run of the card', () => {
    const plan = parseRequestPlan(
      wire({ implementation: { taskId: 812, state: 'running', exitCode: null } }),
    );
    render(<PlanChain plan={plan} />);
    expect(screen.getByText('The planning session has ended.')).toBeTruthy();
    expect(screen.getByText('It made card #812.')).toBeTruthy();
    expect(screen.getByText('Card #812 is running.')).toBeTruthy();
  });

  it('tells a failed run apart', () => {
    const plan = parseRequestPlan(
      wire({ implementation: { taskId: 812, state: 'ended', exitCode: 1 } }),
    );
    render(<PlanChain plan={plan} />);
    expect(screen.getByText('The run of card #812 ended with an error.')).toBeTruthy();
  });

  it('shows the reason a big plan stopped in the Backlog, and no card', () => {
    const plan = parseRequestPlan(
      wire({
        created: { epics: [{ id: 'BIG' }], tasks: [{ id: 1 }, { id: 2 }] },
        followUp: 'The plan has several cards; sent to Backlog.',
      }),
    );
    render(<PlanChain plan={plan} />);
    expect(screen.getByText('The plan has several cards; sent to Backlog.')).toBeTruthy();
    expect(screen.queryByText(/It made card/)).toBeNull();
  });
});
