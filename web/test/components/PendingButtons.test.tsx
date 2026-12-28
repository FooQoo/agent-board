import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import '@/shared/i18n';
import { ConnectionStateView } from '@/pages/monitor/connection/ConnectionStateView';

afterEach(cleanup);

/** The shared waiting display: the name stays, the spinner shows, and the button is blocked. */
function expectWaiting(button: HTMLElement) {
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(button.getAttribute('aria-busy')).toBe('true');
  expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
}

describe('buttons outside a form wait with the shared spinner', () => {
  it('the passcode action keeps its name while the passcode is checked', () => {
    render(<ConnectionStateView status="needs_passcode" checking onSubmit={() => {}} />);
    expectWaiting(screen.getByRole('button', { name: 'Connect' }));
  });
});
