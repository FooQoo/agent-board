import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunNoteInput } from './RunNoteInput';

afterEach(cleanup);

const field = () => screen.getByRole('textbox', { name: 'Note to the run' }) as HTMLTextAreaElement;
const sendButton = () => screen.getByRole('button', { name: 'Send' }) as HTMLButtonElement;

describe('RunNoteInput', () => {
  it('keeps Send off until there is text, and Enter only adds a line', () => {
    const onSend = vi.fn(async () => null);
    render(<RunNoteInput disabledReason={null} onSend={onSend} />);
    expect(sendButton().disabled).toBe(true);
    fireEvent.change(field(), { target: { value: 'first\nsecond' } });
    fireEvent.keyDown(field(), { key: 'Enter' });
    expect(onSend).not.toHaveBeenCalled();
    expect(field().value).toBe('first\nsecond');
    expect(sendButton().disabled).toBe(false);
  });

  it('sends the note with the button or Ctrl+Enter, then clears the field', async () => {
    const onSend = vi.fn(async () => null);
    render(<RunNoteInput disabledReason={null} onSend={onSend} />);
    fireEvent.change(field(), { target: { value: '  use the new API\nplease  ' } });
    fireEvent.click(sendButton());
    await waitFor(() => expect(field().value).toBe(''));
    expect(onSend).toHaveBeenCalledWith('use the new API\nplease');
    fireEvent.change(field(), { target: { value: 'again' } });
    fireEvent.keyDown(field(), { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(onSend).toHaveBeenCalledTimes(2));
  });

  it('keeps the text and shows the reason when the note is refused', async () => {
    const onSend = vi.fn(async () => 'The card is Done.');
    render(<RunNoteInput disabledReason={null} onSend={onSend} />);
    fireEvent.change(field(), { target: { value: 'hello' } });
    fireEvent.click(sendButton());
    expect((await screen.findByRole('alert')).textContent).toBe('The card is Done.');
    expect(field().value).toBe('hello');
  });

  it('is off, with the reason, when the run is not live', () => {
    const onSend = vi.fn(async () => null);
    render(
      <RunNoteInput
        disabledReason="The run is not live, so it cannot take a note."
        onSend={onSend}
      />,
    );
    expect(field().disabled).toBe(true);
    expect(sendButton().disabled).toBe(true);
    expect(screen.getByRole('status').textContent).toBe(
      'The run is not live, so it cannot take a note.',
    );
  });
});
