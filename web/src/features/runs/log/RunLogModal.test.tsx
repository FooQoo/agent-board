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

  it('offers Run, not the message field, once a run has ended with no saved session', async () => {
    stub(false);
    render(<RunLogModal projectId="p1" taskId={7} title="Fix it" onClose={() => {}} />);
    expect(await screen.findByRole('button', { name: 'Run' })).toBeTruthy();
    expect(screen.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    expect(screen.getByText(/starts a new one/)).toBeTruthy();
  });

  it('resumes the saved session from the Resume button, then shows the message field', async () => {
    let running = false;
    const encoder = new TextEncoder();
    const fetcher = vi.fn(async (url: string, init?: RequestInit) => {
      const path = String(url);
      if (path.includes('/run/log')) {
        const snapshot = JSON.stringify({ workId: 3, events: [], nextSeq: 0, live: running });
        return new Response(
          new ReadableStream({
            start(controller) {
              controller.enqueue(encoder.encode(`event: snapshot\ndata: ${snapshot}\n\n`));
              if (!running) {
                controller.enqueue(
                  encoder.encode('event: end\ndata: {"exitCode":0,"endedAt":1}\n\n'),
                );
                controller.close();
              }
            },
          }),
        );
      }
      if (path.endsWith('/run') && init?.method === 'POST') {
        running = true;
        return Response.json({ started: true }, { status: 202 });
      }
      if (path.endsWith('/run')) {
        return Response.json({ state: running ? 'running' : 'ended', savedSession: true });
      }
      if (path.endsWith('/notes')) return Response.json({ notes: [] });
      return Response.json({}, { status: 201 });
    });
    vi.stubGlobal('fetch', fetcher);
    render(
      <RunLogModal
        projectId="p1"
        taskId={7}
        title="Fix it"
        onClose={() => {}}
        onStart={async () => {
          const response = await fetcher('/api/projects/p1/tasks/7/run', { method: 'POST' });
          return response.ok ? null : 'refused';
        }}
      />,
    );
    const resume = await screen.findByRole('button', { name: 'Resume' });
    expect(screen.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    fireEvent.click(resume);
    const field = (await screen.findByRole('textbox', {
      name: 'Note to the run',
    })) as HTMLTextAreaElement;
    await waitFor(() => expect(field.disabled).toBe(false));
    expect(screen.queryByRole('button', { name: 'Resume' })).toBeNull();
  });

  it('shows why a start was refused and keeps the button', async () => {
    stub(false, { state: 'ended', savedSession: true });
    render(
      <RunLogModal
        projectId="p1"
        taskId={7}
        title="Fix it"
        onClose={() => {}}
        onStart={async () => 'The agent has no tool.'}
      />,
    );
    fireEvent.click(await screen.findByRole('button', { name: 'Resume' }));
    expect(await screen.findByText('The agent has no tool.')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Resume' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });

  it('shows that a queued run is waiting for its agent', async () => {
    stub(true, { state: 'queued', savedSession: true, agentLimit: { name: 'Claude', limit: 2 } });
    render(<RunLogModal projectId="p1" taskId={7} title="Fix it" onClose={() => {}} />);
    const queued = (await screen.findByRole('button', { name: 'Queued' })) as HTMLButtonElement;
    expect(queued.disabled).toBe(true);
    expect(screen.getByText('Agent Claude has reached its limit of 2.')).toBeTruthy();
  });

  it('hides the composer and run controls when readOnly is true, even while live or ended', async () => {
    for (const live of [false, true]) {
      const fetcher = stub(live, { state: live ? 'running' : 'ended', savedSession: true });
      const { unmount } = render(
        <RunLogModal
          projectId="p1"
          taskId={7}
          title="Fix it"
          readOnly
          onClose={() => {}}
          onStart={async () => null}
          onStop={async () => null}
        />,
      );
      await waitFor(() =>
        expect(fetcher.mock.calls.some((c) => String(c[0]).includes('/run/log'))).toBe(true),
      );
      expect(await screen.findByRole('heading', { name: 'Run log' })).toBeTruthy();
      expect(screen.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
      expect(screen.queryByRole('button', { name: 'Resume' })).toBeNull();
      expect(screen.queryByRole('button', { name: 'Run' })).toBeNull();
      expect(screen.queryByRole('button', { name: 'Stop the run' })).toBeNull();
      expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/run'))).toBe(false);
      expect(fetcher.mock.calls.some((c) => String(c[0]).endsWith('/agents'))).toBe(false);
      unmount();
    }
  });
});
