import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { StatusLabel } from '../../src/features/tasks/status/StatusLabel';
import { type CardStatus, laneStatus, runStatus } from '../../src/shared/model/cardStatus';
import type { RunStateInfo } from '../../src/shared/model/types';

afterEach(cleanup);

const label = (container: HTMLElement) => container.querySelector('.status-label') as HTMLElement;

describe('StatusLabel', () => {
  it.each([
    ['card', laneStatus('todo'), 'todo', 'outline', null],
    ['card', laneStatus('doing'), 'doing', 'default', null],
    ['card', laneStatus('done'), 'done', 'secondary', 'lucide-check'],
    ['agent', runStatus('idle'), 'idle', 'muted', null],
    ['agent', runStatus('running'), 'running', 'secondary', 'lucide-loader'],
    ['agent', runStatus('paused'), 'paused', 'outline', 'lucide-clock'],
  ] as const)('shows a %s state %#', (kind, status: CardStatus, modifier, variant, icon) => {
    const { container } = render(<StatusLabel status={status} />);
    const badge = label(container);
    expect(badge.getAttribute('data-slot')).toBe('badge');
    expect(badge.getAttribute('data-variant')).toBe(variant);
    expect(badge.classList.contains(`status-label--${kind}`)).toBe(true);
    expect(badge.classList.contains(`status-label--${modifier}`)).toBe(true);
    const svgs = badge.querySelectorAll('svg');
    expect(svgs).toHaveLength(icon ? 1 : 0);
    if (icon) {
      expect(svgs[0]?.classList.contains(icon)).toBe(true);
      expect(svgs[0]?.getAttribute('aria-hidden')).toBe('true');
    }
  });

  it('shows a waiting task as the pending badge over its run state', () => {
    const { container } = render(<StatusLabel status={runStatus('running', true)} />);
    const badge = label(container);
    expect(badge.getAttribute('data-variant')).toBe('pending');
    expect(badge.textContent).toBe('Awaiting answer');
    expect(badge.classList.contains('status-label--awaiting-answer')).toBe(true);
    expect(badge.querySelector('svg')?.classList.contains('lucide-pause')).toBe(true);
  });

  it('marks only the running loader as spinning so that the board task can animate it', () => {
    const { container } = render(<StatusLabel status={runStatus('running')} />);
    expect(container.querySelector('svg.spinner')).not.toBeNull();
  });

  it('follows a run state with the reason the scheduler gave', () => {
    const info: RunStateInfo = {
      state: 'paused',
      reason: 'stopped_by_person',
      since: null,
      retryAt: null,
      startable: true,
      source: 'scheduler',
    };
    const { container } = render(<StatusLabel status={runStatus('paused', false, info)} />);
    const badge = label(container);
    expect(badge.getAttribute('data-reason')).toBe('stopped_by_person');
    expect(badge.textContent).toMatch(/^Paused · /);
  });
});
