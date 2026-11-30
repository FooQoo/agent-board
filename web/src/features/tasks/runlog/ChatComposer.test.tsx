import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ChatComposer, type ComposerMode } from './ChatComposer';

afterEach(() => {
  cleanup();
  sessionStorage.clear();
  vi.unstubAllGlobals();
});

const field = () => screen.getByRole('textbox', { name: 'Note to the run' }) as HTMLTextAreaElement;

function setup(
  over: Partial<{
    mode: ComposerMode;
    disabledReason: string | null;
    working: boolean;
    onStop: (() => Promise<string | null>) | undefined;
  }> = {},
) {
  const onSend = vi.fn(async () => {});
  const onStop = 'onStop' in over ? over.onStop : vi.fn(async () => null);
  const view = render(
    <ChatComposer
      projectId="p1"
      taskId={4}
      mode={over.mode ?? 'live'}
      disabledReason={over.disabledReason ?? null}
      working={over.working ?? false}
      onSend={onSend}
      onStop={onStop}
    />,
  );
  return { onSend, onStop, view };
}

const coarse = (on: boolean) =>
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: on && query.includes('coarse') }));

describe('ChatComposer', () => {
  it('sends with Enter on a computer, adds a line with Shift+Enter, and ignores Enter while composing', async () => {
    coarse(false);
    const { onSend } = setup();
    fireEvent.change(field(), { target: { value: ' hello ' } });
    fireEvent.keyDown(field(), { key: 'Enter', shiftKey: true });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.keyDown(field(), { key: 'Enter', isComposing: true });
    fireEvent.keyDown(field(), { key: 'Enter', keyCode: 229 });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.keyDown(field(), { key: 'Enter' });
    await waitFor(() => expect(onSend).toHaveBeenCalledWith('hello'));
    expect(field().value).toBe('');
  });

  it('adds a line with Enter on a phone and sends with the button', async () => {
    coarse(true);
    const { onSend } = setup();
    fireEvent.change(field(), { target: { value: 'a\nb' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(onSend).toHaveBeenCalledWith('a\nb'));
  });

  it('is one button: Stop while the agent works and the field is empty, Send once there is text', () => {
    coarse(false);
    const { onStop } = setup({ working: true });
    const stop = screen.getByRole('button', { name: 'Stop the run' });
    fireEvent.click(stop);
    expect(onStop).toHaveBeenCalledTimes(1);
    fireEvent.change(field(), { target: { value: 'x' } });
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    expect((screen.getByRole('button', { name: 'Send' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });

  it('shows no Stop while the agent is idle, and Send is off with no text', () => {
    setup({ working: false });
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    expect((screen.getByRole('button', { name: 'Send' }) as HTMLButtonElement).disabled).toBe(true);
  });

  it('says why it is off and labels the button for a resume', () => {
    const { view } = setup({ disabledReason: 'The run is not live.' });
    expect(field().disabled).toBe(true);
    expect(screen.getByRole('status').textContent).toBe('The run is not live.');
    view.unmount();
    setup({ mode: 'resume' });
    expect(screen.getByRole('button', { name: 'Send and resume' })).toBeTruthy();
  });

  it('keeps the draft of the card and shows a counter near the limit', () => {
    const { view } = setup();
    fireEvent.change(field(), { target: { value: 'half written' } });
    view.unmount();
    setup();
    expect(field().value).toBe('half written');
    fireEvent.change(field(), { target: { value: 'x'.repeat(19_000) } });
    expect(screen.getByText('19,000 / 20,000')).toBeTruthy();
  });

  it('shows the reason when Stop is refused', async () => {
    const { onStop } = setup({ working: true, onStop: vi.fn(async () => 'Still starting.') });
    expect(onStop).toBeDefined();
    fireEvent.click(screen.getByRole('button', { name: 'Stop the run' }));
    expect((await screen.findByRole('alert')).textContent).toBe('Still starting.');
  });
});
