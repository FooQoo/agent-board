import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { TaskCard } from '../../src/features/tasks/card/TaskCard';
import { i18n } from '../../src/shared/i18n';
import { fixtureTask, makeTask } from '../fixtures';

const noop = () => {};

describe('Task', () => {
  it('shows the id, title and the local update time', () => {
    render(<TaskCard task={fixtureTask(14)} selected={false} onSelect={noop} />);
    expect(screen.getByText('#14')).toBeTruthy();
    expect(screen.getByText('Prepare the Windows build')).toBeTruthy();
    expect(screen.getByText('10/02 10:08')).toBeTruthy();
  });

  it('shows no state label in any lane: the lane says it', () => {
    for (const id of [14, 11, 8]) {
      const { container, unmount } = render(
        <TaskCard task={fixtureTask(id)} selected={false} onSelect={noop} />,
      );
      expect(container.querySelector('.status-label')).toBeNull();
      for (const label of ['Idle', 'Running', 'Paused'])
        expect(screen.queryByText(label)).toBeNull();
      unmount();
    }
  });

  it('shows acceptance progress in the chip row under the id line, not in the footer', () => {
    const task = makeTask({
      id: 42,
      acceptance: [{ id: 'AC-1', text: 'Ready', done: false }],
    });
    const { container } = render(<TaskCard task={task} selected={false} onSelect={noop} />);
    expect(container.querySelector('.card__side .acceptance-chip')).not.toBeNull();
    expect(container.querySelector('.card__foot .acceptance-chip')).toBeNull();
  });

  it('keeps task input and time when the language changes', async () => {
    const task = makeTask({
      id: 40,
      title: 'Keep this title as entered',
      taskStatus: 'doing',
      updatedAt: '2026-10-02T10:08:00Z',
    });
    try {
      render(<TaskCard task={task} selected={true} onSelect={noop} />);
      expect(screen.getByText('10/02 10:08')).toBeTruthy();
      await act(async () => {
        await i18n.changeLanguage('ja');
      });
      expect(screen.getByText('10/02 10:08')).toBeTruthy();
      expect(screen.getByText('Keep this title as entered')).toBeTruthy();
      expect(screen.getByRole('button').getAttribute('aria-current')).toBe('true');
    } finally {
      await i18n.changeLanguage('en');
    }
  });

  it('renders markup in a title as plain text', () => {
    const task = makeTask({ id: 30, title: '<b>Bold</b> <script>alert(1)</script>' });
    const { container } = render(<TaskCard task={task} selected={false} onSelect={noop} />);
    expect(screen.getByText('<b>Bold</b> <script>alert(1)</script>')).toBeTruthy();
    expect(container.querySelector('b')).toBeNull();
    expect(container.querySelector('script')).toBeNull();
  });

  it('reflects the selection and reports clicks', async () => {
    const onSelect = vi.fn();
    const { rerender } = render(
      <TaskCard task={fixtureTask(8)} selected={false} onSelect={onSelect} />,
    );
    const button = screen.getByRole('button', { name: /Initialize the board/ });
    expect(button.getAttribute('aria-current')).toBe('false');
    await userEvent.click(button);
    expect(onSelect).toHaveBeenCalledWith(8);
    rerender(<TaskCard task={fixtureTask(8)} selected={true} onSelect={onSelect} />);
    expect(button.getAttribute('aria-current')).toBe('true');
  });

  it('draws the grip as decoration that cannot take focus', async () => {
    const { container } = render(
      <TaskCard task={fixtureTask(8)} selected={false} onSelect={noop} />,
    );
    const grip = container.querySelector('svg.grip');
    expect(grip).not.toBeNull();
    expect(grip?.getAttribute('aria-hidden')).toBe('true');
    expect(grip?.getAttribute('focusable')).toBe('false');
    const button = screen.getByRole('button');
    await userEvent.tab();
    expect(document.activeElement).toBe(button);
    await userEvent.tab();
    expect(document.activeElement).toBe(document.body);
  });
});
