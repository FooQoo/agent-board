import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { ApprovalChoices } from './ApprovalChoices';

describe('ApprovalChoices', () => {
  it('offers two choices and decides with the one that was pressed', () => {
    const onDecide = vi.fn();
    render(<ApprovalChoices disabled={false} failed={false} onDecide={onDecide} />);
    fireEvent.click(screen.getByRole('button', { name: 'Approve' }));
    fireEvent.click(screen.getByRole('button', { name: 'Deny' }));
    expect(onDecide.mock.calls).toEqual([['approve'], ['deny']]);
  });

  it('disables both choices while a decision is on its way and shows a failed one', () => {
    render(<ApprovalChoices disabled failed onDecide={vi.fn()} />);
    expect(screen.getByRole('button', { name: 'Approve' })).toHaveProperty('disabled', true);
    expect(screen.getByRole('button', { name: 'Deny' })).toHaveProperty('disabled', true);
    expect(screen.getByRole('alert').textContent).toContain('Could not send your answer');
  });
});
