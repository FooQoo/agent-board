import { cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { StatusLabel } from '../../src/features/tasks/status/StatusLabel';
import { type CardStatus, laneStatus } from '../../src/shared/model/cardStatus';

afterEach(cleanup);

const label = (container: HTMLElement) => container.querySelector('.status-label') as HTMLElement;

describe('StatusLabel', () => {
  it.each([
    ['card', laneStatus('todo'), 'todo', 'outline', null],
    ['card', laneStatus('doing'), 'doing', 'default', null],
    ['card', laneStatus('done'), 'done', 'secondary', 'lucide-check'],
    ['card', laneStatus('backlog'), 'backlog', 'outline', null],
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
});
