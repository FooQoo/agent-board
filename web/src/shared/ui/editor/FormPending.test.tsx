import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { DialogFrame } from '../dialog-frame/DialogFrame';
import { EditorShell } from './EditorShell';

afterEach(cleanup);

/** A response the test answers when it chooses. */
function gate<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function expectWaiting(button: HTMLElement) {
  expect((button as HTMLButtonElement).disabled).toBe(true);
  expect(button.getAttribute('aria-busy')).toBe('true');
  expect(button.querySelector('.spinner-ui__icon')).not.toBeNull();
}

function expectIdle(button: HTMLElement) {
  expect(button.getAttribute('aria-busy')).toBeNull();
  expect(button.querySelector('.spinner-ui__icon')).toBeNull();
}

describe('DialogFrame submit', () => {
  it('keeps the label, shows the spinner, refuses a second submit, and retries after a failure', async () => {
    let pending = gate<void>();
    const save = vi.fn(() => pending.promise);
    const onClose = vi.fn();
    render(
      <DialogFrame
        title="Create task"
        submitLabel="Create"
        onClose={onClose}
        validate={() => null}
        save={save}
      >
        <input aria-label="Task title" defaultValue="A task" />
      </DialogFrame>,
    );
    const submit = screen.getByRole('button', { name: 'Create' });
    expect(submit.getAttribute('type')).toBe('submit');
    expectIdle(submit);

    fireEvent.click(submit);
    expectWaiting(screen.getByRole('button', { name: 'Create' }));
    // Enter in the field submits the same form, and is refused while the first save waits.
    fireEvent.submit(screen.getByLabelText('Task title').closest('form') as HTMLFormElement);
    expect(save).toHaveBeenCalledTimes(1);

    await act(async () => pending.reject(new Error('Temporary failure')));
    expect(screen.getByRole('alert').textContent).toBe('Temporary failure');
    expectIdle(screen.getByRole('button', { name: 'Create' }));
    expect((screen.getByLabelText('Task title') as HTMLInputElement).value).toBe('A task');

    pending = gate<void>();
    fireEvent.click(screen.getByRole('button', { name: 'Create' }));
    await act(async () => pending.resolve());
    expect(save).toHaveBeenCalledTimes(2);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});

function Shell({ onSave }: { onSave: () => Promise<void> }) {
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const save = () => {
    if (saving) return;
    setSaving(true);
    setError(null);
    onSave()
      .catch(() => setError('Could not save'))
      .finally(() => setSaving(false));
  };
  return (
    <EditorShell
      title="Edit"
      badge=""
      dirty
      saving={saving}
      error={error}
      onClose={() => {}}
      onSave={save}
      submitLabel="Save"
    >
      <textarea aria-label="Body" defaultValue="Line 1" />
    </EditorShell>
  );
}

describe('EditorShell submit', () => {
  it('submits the footer form from the button and from Ctrl+S, with the same waiting display', async () => {
    let pending = gate<void>();
    const onSave = vi.fn(() => pending.promise);
    render(<Shell onSave={onSave} />);
    const save = screen.getByRole('button', { name: 'Save' });
    expect(save.getAttribute('type')).toBe('submit');
    expect(save.closest('form')?.classList.contains('editor__footer')).toBe(true);

    fireEvent.keyDown(document, { key: 's', ctrlKey: true });
    expect(onSave).toHaveBeenCalledTimes(1);
    expectWaiting(screen.getByRole('button', { name: 'Save' }));
    expect(screen.getByRole('status').textContent).toBe('Saving…');

    await act(async () => pending.reject(new Error('down')));
    expect(screen.getByRole('alert').textContent).toContain('Could not save');
    expectIdle(screen.getByRole('button', { name: 'Save' }));
    expect((screen.getByLabelText('Body') as HTMLTextAreaElement).value).toBe('Line 1');

    pending = gate<void>();
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(onSave).toHaveBeenCalledTimes(2);
    await act(async () => pending.resolve());
  });

  it('keeps the footer a plain row when the dialog does not save', () => {
    const { container } = render(
      <EditorShell
        title="Docs"
        badge=""
        dirty={false}
        saving={false}
        error={null}
        onClose={() => {}}
      >
        <p>Read only</p>
      </EditorShell>,
    );
    expect(container.ownerDocument.querySelector('.editor__footer')?.tagName).toBe('DIV');
  });
});
