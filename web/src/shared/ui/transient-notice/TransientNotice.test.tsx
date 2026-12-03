import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { i18n } from '@/shared/i18n';
import { Dialog, DialogContent, DialogTitle } from '@/shared/ui/dialog';
import { Drawer } from '@/shared/ui/drawer';
import { TransientNotice } from './TransientNotice';

describe('TransientNotice', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    window.matchMedia = vi.fn().mockReturnValue({ matches: true }) as never;
  });
  afterEach(async () => {
    vi.useRealTimers();
    await i18n.changeLanguage('en');
  });

  it('shows the message as a status with a tone and no separate close button', () => {
    render(<TransientNotice message="Could not move" onDismiss={() => {}} />);
    const notice = screen.getByRole('status');
    expect(notice.textContent).toBe('Could not move');
    expect(notice.getAttribute('data-tone')).toBe('error');
    const buttons = screen.getAllByRole('button');
    expect(buttons).toHaveLength(1);
    expect(buttons[0]?.getAttribute('aria-label')).toBe('Could not move — Tap to dismiss');
  });

  it('draws nothing without a message', () => {
    render(<TransientNotice message={null} onDismiss={() => {}} />);
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('goes away by itself after 6 seconds', () => {
    const onDismiss = vi.fn();
    render(<TransientNotice message="Could not move" onDismiss={onDismiss} />);
    act(() => vi.advanceTimersByTime(5999));
    expect(onDismiss).not.toHaveBeenCalled();
    act(() => vi.advanceTimersByTime(1));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('is dismissed immediately when clicked under reduced motion', () => {
    const onDismiss = vi.fn();
    render(<TransientNotice message="Could not move" onDismiss={onDismiss} />);
    fireEvent.click(screen.getByRole('button', { name: 'Could not move — Tap to dismiss' }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('plays the exit before it dismisses when motion is allowed', () => {
    window.matchMedia = vi.fn().mockReturnValue({ matches: false }) as never;
    const onDismiss = vi.fn();
    render(<TransientNotice message="Could not move" onDismiss={onDismiss} />);
    const button = screen.getByRole('button', { name: 'Could not move — Tap to dismiss' });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(onDismiss).not.toHaveBeenCalled();
    expect(screen.getByRole('status').getAttribute('data-leaving')).toBe('true');
    act(() => vi.advanceTimersByTime(150));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('dismisses with Enter and Space from the keyboard', async () => {
    vi.useRealTimers();
    const user = userEvent.setup();
    const onDismissEnter = vi.fn();
    const first = render(<TransientNotice message="Enter notice" onDismiss={onDismissEnter} />);
    const enterButton = screen.getByRole('button', { name: 'Enter notice — Tap to dismiss' });
    enterButton.focus();
    await user.keyboard('{Enter}');
    expect(onDismissEnter).toHaveBeenCalledTimes(1);
    first.unmount();

    const onDismissSpace = vi.fn();
    render(<TransientNotice message="Space notice" onDismiss={onDismissSpace} />);
    const spaceButton = screen.getByRole('button', { name: 'Space notice — Tap to dismiss' });
    spaceButton.focus();
    await user.keyboard(' ');
    expect(onDismissSpace).toHaveBeenCalledTimes(1);
  });

  it('labels the dismissible notice in Japanese', async () => {
    await i18n.changeLanguage('ja');
    render(<TransientNotice message="移動できませんでした" onDismiss={() => {}} />);
    expect(
      screen.getByRole('button', { name: '移動できませんでした（タップして閉じる）' }),
    ).toBeTruthy();
  });

  it('dismisses over an open drawer without closing the drawer', () => {
    const onDismiss = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <>
        <Drawer open onOpenChange={onOpenChange} identity="#1" title="Card detail">
          <p>Body</p>
        </Drawer>
        <TransientNotice message="Assigned to Codex" tone="success" onDismiss={onDismiss} />
      </>,
    );
    const button = screen.getByRole('button', {
      name: 'Assigned to Codex — Tap to dismiss',
      hidden: true,
    });
    fireEvent.pointerDown(button);
    fireEvent.click(button);
    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it('dismisses over an open dialog without closing the dialog', () => {
    const onDismiss = vi.fn();
    const onOpenChange = vi.fn();
    render(
      <>
        <Dialog open onOpenChange={onOpenChange}>
          <DialogContent>
            <DialogTitle>Sample dialog</DialogTitle>
          </DialogContent>
        </Dialog>
        <TransientNotice message="Locked while running" tone="info" onDismiss={onDismiss} />
      </>,
    );
    const button = screen.getByRole('button', {
      name: 'Locked while running — Tap to dismiss',
      hidden: true,
    });
    fireEvent.pointerDown(button);
    fireEvent.click(button);
    expect(onDismiss).toHaveBeenCalledTimes(1);
    expect(onOpenChange).not.toHaveBeenCalled();
  });
});
