import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ChatComposer, type ComposerMode, STOP_GUARD_MS } from './ChatComposer';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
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
  it('keeps Send, not Stop, for a moment after a note is sent', () => {
    coarse(false);
    vi.useFakeTimers();
    const { onSend } = setup({ working: true });
    expect(screen.getByRole('button', { name: 'Stop the run' })).toBeDefined();
    fireEvent.change(field(), { target: { value: 'hi' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onSend).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    expect((screen.getByRole('button', { name: 'Send' }) as HTMLButtonElement).disabled).toBe(true);
    act(() => {
      vi.advanceTimersByTime(STOP_GUARD_MS - 1);
    });
    expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.getByRole('button', { name: 'Stop the run' })).toBeDefined();
  });

  it('clears the guard timer on unmount', () => {
    coarse(false);
    vi.useFakeTimers();
    const { view } = setup({ working: true });
    fireEvent.change(field(), { target: { value: 'hi' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    view.unmount();
    expect(vi.getTimerCount()).toBe(0);
  });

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
    await waitFor(() => expect(onSend).toHaveBeenCalledWith('hello', []));
    expect(field().value).toBe('');
  });

  it('adds a line with Enter on a phone and sends with the button', async () => {
    coarse(true);
    const { onSend } = setup();
    fireEvent.change(field(), { target: { value: 'a\nb' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onSend).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(onSend).toHaveBeenCalledWith('a\nb', []));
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

  it('attaches pictures by the picker, paste, and drop, and sends them with the text', async () => {
    coarse(false);
    URL.createObjectURL = vi.fn(() => 'blob:x');
    URL.revokeObjectURL = vi.fn();
    const { onSend } = setup();
    const png = (name: string) => new File(['x'], name, { type: 'image/png' });
    fireEvent.change(screen.getByTestId('composer-picker'), { target: { files: [png('a.png')] } });
    fireEvent.paste(field(), { clipboardData: { files: [png('b.png')] } });
    fireEvent.drop(field(), { dataTransfer: { files: [png('c.png')], types: ['Files'] } });
    await waitFor(() => expect(screen.getAllByRole('listitem')).toHaveLength(3));
    // Pictures alone are not sent: the server needs text.
    expect(screen.getByText('Write a message to send with the images.')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Send' }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(field(), { target: { value: 'look' } });
    fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(onSend).toHaveBeenCalled());
    const [text, sent] = onSend.mock.calls[0] as unknown as [string, { name: string }[]];
    expect(text).toBe('look');
    expect(sent.map((a) => a.name)).toEqual(['a.png', 'b.png', 'c.png']);
    await waitFor(() => expect(screen.queryAllByRole('listitem')).toHaveLength(0));
  });

  it('refuses a wrong format and a twenty-first picture before sending', async () => {
    URL.createObjectURL = vi.fn(() => 'blob:x');
    URL.revokeObjectURL = vi.fn();
    setup();
    const picker = screen.getByTestId('composer-picker');
    fireEvent.change(picker, {
      target: { files: [new File(['x'], 'a.bmp', { type: 'image/bmp' })] },
    });
    expect((await screen.findByRole('alert')).textContent).toContain('not a supported format');
    const many = Array.from(
      { length: 21 },
      (_, i) => new File(['x'], `${i}.png`, { type: 'image/png' }),
    );
    fireEvent.change(picker, { target: { files: many } });
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('up to 20 images'));
    expect(screen.queryAllByRole('listitem')).toHaveLength(0);
  });
});
