import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { makeTask } from '../../../../.storybook/support/fixtures';
import { Board } from './Board';

afterEach(cleanup);

/** A band with a state of its own, like the list of messages with an answer being typed. */
function Band() {
  const [text, setText] = useState('');
  return <input aria-label="Note" value={text} onChange={(event) => setText(event.target.value)} />;
}

describe('Board', () => {
  it('keeps the band and what is typed in it when a card changes lane', () => {
    const props = {
      message: null,
      selectedId: null,
      onSelect: vi.fn(),
      onRetry: vi.fn(),
      onMove: vi.fn(),
      band: <Band />,
    };
    const { rerender } = render(
      <Board {...props} tasks={[makeTask({ id: 1, title: 'First', taskStatus: 'todo' })]} />,
    );
    fireEvent.change(screen.getByRole('textbox', { name: 'Note' }), {
      target: { value: 'My answer' },
    });

    // The card moves to Doing: the lanes reset their drag controller, but not the band above them.
    rerender(
      <Board {...props} tasks={[makeTask({ id: 1, title: 'First', taskStatus: 'doing' })]} />,
    );
    const note = screen.getByRole('textbox', { name: 'Note' }) as HTMLInputElement;
    expect(note.value).toBe('My answer');
  });
});
