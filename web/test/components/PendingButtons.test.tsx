import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { SendConfirm } from '@/features/backlog/SendConfirm';
import { MessageFooter } from '@/features/messages/center/MessageFooter';
import { PlanOutcome } from '@/features/messages/center/PlanOutcome';
import { planningOf } from '@/features/messages/center/model/requestPlan';
import { ConnectionStateView } from '@/pages/monitor/connection/ConnectionStateView';

afterEach(cleanup);

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

/** The shared waiting display: the name stays, the spinner shows, and the button is blocked. */
function expectWaiting(button: HTMLElement) {
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(button.getAttribute('aria-busy')).toBe('true');
  expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
}

function expectIdle(button: HTMLElement) {
  expect(button.getAttribute('aria-busy')).toBeNull();
  expect(button.querySelector('.spinner-ui__icon')).toBeNull();
}

describe('buttons outside a form wait with the shared spinner', () => {
  it('Send answer keeps its name, waits, and does not submit a form around it', () => {
    const onSend = vi.fn();
    const onSubmit = vi.fn((event: React.FormEvent) => event.preventDefault());
    const footer = (busy: boolean) => (
      <form onSubmit={onSubmit}>
        <MessageFooter
          back={null}
          sendable
          canSend={!busy}
          busy={busy}
          onLater={() => {}}
          onSend={onSend}
        />
      </form>
    );
    const { rerender } = render(footer(false));
    const send = screen.getByRole('button', { name: 'Send answer' });
    expect(send.getAttribute('type')).toBe('button');
    expectIdle(send);
    fireEvent.click(send);
    expect(onSend).toHaveBeenCalledTimes(1);
    expect(onSubmit).not.toHaveBeenCalled();

    rerender(footer(true));
    expectWaiting(screen.getByRole('button', { name: 'Send answer' }));
    fireEvent.click(screen.getByRole('button', { name: 'Send answer' }));
    expect(onSend).toHaveBeenCalledTimes(1);

    rerender(footer(false));
    expectIdle(screen.getByRole('button', { name: 'Send answer' }));
  });

  it('Send again keeps its name while the request is sent again', () => {
    const value = planningOf({
      state: 'failed',
      endedAt: '2026-11-30T09:00:00Z',
      cards: [],
      failure: 'empty',
    });
    if (!value) throw new Error('no plan');
    const { rerender } = render(
      <PlanOutcome plan={value} projectId={PROJECT} busy={false} onResend={() => {}} />,
    );
    expectIdle(screen.getByRole('button', { name: 'Send again' }));
    rerender(<PlanOutcome plan={value} projectId={PROJECT} busy onResend={() => {}} />);
    expectWaiting(screen.getByRole('button', { name: 'Send again' }));
  });

  it('the send confirmation keeps its check and shows the spinner on its confirm', () => {
    const onConfirm = vi.fn();
    const props = {
      kind: 'dialog' as const,
      count: 1,
      warned: [],
      onConfirm,
      onCancel: () => {},
    };
    const { rerender } = render(<SendConfirm {...props} busy={false} />);
    const confirm = screen.getByRole('button', { name: 'Send to Todo' });
    // The check comes first: without it the confirm does nothing.
    expect((confirm as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getByRole('checkbox'));
    fireEvent.click(screen.getByRole('button', { name: 'Send to Todo' }));
    expect(onConfirm).toHaveBeenCalledTimes(1);

    rerender(<SendConfirm {...props} busy />);
    expectWaiting(screen.getByRole('button', { name: 'Send to Todo' }));
    expect((screen.getByRole('button', { name: 'Cancel' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
  });

  it('the passcode action keeps its name while the passcode is checked', () => {
    render(<ConnectionStateView status="needs_passcode" checking onSubmit={() => {}} />);
    expectWaiting(screen.getByRole('button', { name: 'Connect' }));
  });
});
