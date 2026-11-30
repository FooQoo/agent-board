import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunLogModal } from './RunLogModal';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function stub(
  live: boolean,
  runBody: unknown = { state: live ? 'running' : 'ended', savedSession: false },
) {
  const encoder = new TextEncoder();
  const fetcher = vi.fn(async (url: string, _init?: RequestInit) => {
    if (String(url).includes('/run/log')) {
      const body =
        `event: snapshot\ndata: {"workId":3,"events":[],"nextSeq":0,"live":${live}}\n\n` +
        (live ? '' : 'event: end\ndata: {"exitCode":0,"endedAt":1}\n\n');
      return new Response(
        new ReadableStream({
          start(controller) {
            controller.enqueue(encoder.encode(body));
            if (!live) controller.close();
          },
        }),
      );
    }
    if (String(url).endsWith('/run')) return Response.json(runBody);
    if (String(url).endsWith('/notes')) return Response.json({ notes: [] });
    return Response.json({ request: {} }, { status: 201 });
  });
  vi.stubGlobal('fetch', fetcher);
  return fetcher;
}

describe('RunLogModal', () => {
  it('sends a note to the card of a live run through the note route', async () => {
    const fetcher = stub(true);
    render(<RunLogModal projectId="p1" taskId={7} title="Fix it" onClose={() => {}} />);
    const field = (await screen.findByRole('textbox', {
      name: 'Note to the run',
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(field.disabled).toBe(false));
    fireEvent.change(field, { target: { value: 'Use the new API.' } });
    fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() => expect(field.value).toBe(''));
    const call = fetcher.mock.calls.find((c) => String(c[0]).endsWith('/messages/requests'));
    const init = call?.[1] as RequestInit;
    expect(init.method).toBe('POST');
    const form = init.body as FormData;
    expect(form.get('text')).toBe('Use the new API.');
    expect(form.get('targetTaskId')).toBe('7');
    expect(form.get('plan')).toBeNull();
  });

  it('turns the field off once the run has ended', async () => {
    stub(false);
    render(<RunLogModal projectId="p1" taskId={7} title="Fix it" onClose={() => {}} />);
    await waitFor(() => expect(screen.getByText(/not live and has no saved session/)).toBeTruthy());
    expect(
      (screen.getByRole('textbox', { name: 'Note to the run' }) as HTMLTextAreaElement).disabled,
    ).toBe(true);
  });

  it('offers to send and resume when the ended run has a saved session', async () => {
    const fetcher = stub(false, { state: 'ended', savedSession: true });
    render(<RunLogModal projectId="p1" taskId={7} title="Fix it" onClose={() => {}} />);
    const field = (await screen.findByRole('textbox', {
      name: 'Note to the run',
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(field.disabled).toBe(false));
    fireEvent.change(field, { target: { value: 'Carry on.' } });
    fireEvent.click(screen.getByRole('button', { name: 'Send and resume' }));
    await waitFor(() =>
      expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/messages/requests'))).toBe(
        true,
      ),
    );
  });
});
