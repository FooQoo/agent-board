import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RunLogView } from './RunLogView';
import type { LogEvent } from './runLogModel';
import { EPIC_EVENTS } from './epicRunSamples';
import { manyEvents } from './runLogSamples';

afterEach(cleanup);

const say = (seq: number): LogEvent => ({ seq, kind: 'assistant_text', text: `message ${seq}` });
const OUTPUT = Array.from({ length: 20 }, (_, i) => `line ${i + 1}`).join('\n');
const tool: LogEvent[] = [
  {
    seq: 0,
    kind: 'tool_call',
    tool: { id: 'a', name: 'Bash', input: 'ls -la', inputTruncated: false },
  },
  {
    seq: 1,
    kind: 'tool_result',
    result: { toolId: 'a', output: OUTPUT, truncated: true, totalBytes: 99999, isError: false },
  },
];

function metrics(el: HTMLElement, values: { scrollHeight: number; clientHeight: number }) {
  Object.defineProperty(el, 'scrollHeight', { configurable: true, value: values.scrollHeight });
  Object.defineProperty(el, 'clientHeight', { configurable: true, value: values.clientHeight });
}

describe('RunLogView', () => {
  it('shows a notice before the first snapshot and while the run is quiet', () => {
    const { rerender } = render(<RunLogView events={[]} status="connecting" loaded={false} />);
    expect(screen.getByText('Connecting…')).toBeTruthy();
    rerender(<RunLogView events={[]} status="open" loaded />);
    expect(screen.getByText(/Waiting for the run/)).toBeTruthy();
    rerender(<RunLogView events={[]} status="error" loaded={false} error="No run." />);
    expect(screen.getByRole('alert').textContent).toBe('No run.');
  });

  it('collapses a long tool output and expands it on request', () => {
    render(<RunLogView events={tool} status="open" loaded />);
    expect(screen.queryByLabelText('Output')).toBeNull();
    const group = screen.getByRole('button', { name: /Bash/ });
    expect(group.getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(group);
    expect(group.getAttribute('aria-expanded')).toBe('true');
    const output = screen.getByLabelText('Output');
    expect(output.textContent?.split('\n')).toHaveLength(6);
    expect(screen.getByText('The output was cut; 99999 bytes in total.')).toBeTruthy();
    const toggle = screen.getByRole('button', { name: 'Show all (20 lines)' });
    expect(toggle.getAttribute('aria-expanded')).toBe('false');
    fireEvent.click(toggle);
    expect(screen.getByLabelText('Output').textContent?.split('\n')).toHaveLength(20);
    fireEvent.click(screen.getByRole('button', { name: 'Show less' }));
    expect(screen.getByLabelText('Output').textContent?.split('\n')).toHaveLength(6);
  });

  it('shows a short output whole, with no toggle', () => {
    const events = [
      tool[0] as LogEvent,
      {
        ...(tool[1] as LogEvent),
        result: { toolId: 'a', output: 'ok', truncated: false, totalBytes: 2, isError: true },
      },
    ];
    render(<RunLogView events={events} status="open" loaded />);
    // The failure shows on the closed group's line.
    expect(screen.getByText('Failed')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: /Bash/ }));
    expect(screen.queryByRole('button', { name: /Show/ })).toBeNull();
    expect(screen.getAllByText('Failed')).toHaveLength(2);
  });

  it('floats the control for earlier runs without a count, with the reason it could not load', () => {
    render(
      <RunLogView
        events={[say(5)]}
        status="open"
        loaded
        onLoadEarlier={async () => {}}
        earlierError="offline"
      />,
    );
    const button = screen.getByRole('button', { name: 'Load earlier runs' });
    expect(button.closest('.runlog__earlier')).toBeTruthy();
    expect(screen.queryByText(/earlier events/)).toBeNull();
    expect(screen.getByRole('alert').textContent).toContain('offline');
  });

  it('follows the bottom, and after scrolling up counts the new messages, not the tool calls', () => {
    const view = render(<RunLogView events={manyEvents(2)} status="open" loaded />);
    const scroller = screen.getByRole('log');
    metrics(scroller, { scrollHeight: 1000, clientHeight: 200 });
    // Following: a new step moves the view to the bottom and shows no button.
    view.rerender(<RunLogView events={manyEvents(3)} status="open" loaded />);
    expect(scroller.scrollTop).toBe(1000);
    expect(screen.queryByRole('button', { name: /new message/ })).toBeNull();

    // Scrolled up: the view stays, and the button counts the messages (each step has one, and a call).
    scroller.scrollTop = 100;
    fireEvent.scroll(scroller);
    view.rerender(<RunLogView events={manyEvents(5)} status="open" loaded />);
    expect(scroller.scrollTop).toBe(100);
    const jump = screen.getByRole('button', { name: '2 new messages' });
    fireEvent.click(jump);
    expect(scroller.scrollTop).toBe(1000);
    expect(screen.queryByRole('button', { name: /new message/ })).toBeNull();

    // Back at the bottom it follows again.
    view.rerender(<RunLogView events={manyEvents(6)} status="open" loaded />);
    expect(scroller.scrollTop).toBe(1000);
  });

  it('does not count tool events as news', () => {
    const view = render(<RunLogView events={manyEvents(1)} status="open" loaded />);
    const scroller = screen.getByRole('log');
    metrics(scroller, { scrollHeight: 1000, clientHeight: 200 });
    scroller.scrollTop = 0;
    fireEvent.scroll(scroller);
    view.rerender(
      <RunLogView
        events={[...manyEvents(1), ...tool.map((e) => ({ ...e, seq: e.seq + 10 }))]}
        status="open"
        loaded
      />,
    );
    expect(screen.queryByRole('button', { name: /new message/ })).toBeNull();
    view.rerender(<RunLogView events={manyEvents(2)} status="open" loaded />);
    expect(screen.getByRole('button', { name: '1 new message' })).toBeTruthy();
  });

  it('tells a screen reader about a finished message in a polite region, apart from the list', async () => {
    const view = render(<RunLogView events={manyEvents(1)} status="open" loaded live />);
    expect(screen.getByRole('log').getAttribute('aria-live')).toBe('off');
    view.rerender(<RunLogView events={manyEvents(2)} status="open" loaded live />);
    const region = screen
      .getAllByRole('status')
      .find((el) => el.getAttribute('aria-live') === 'polite');
    await waitFor(() => expect(region?.textContent).toContain('Step 2'), { timeout: 2000 });
    view.rerender(<RunLogView events={manyEvents(2)} status="ended" loaded live={false} />);
    await waitFor(() => expect(region?.textContent).toContain('The run ended.'), { timeout: 2000 });
  });

  it('keeps an output open when more events arrive', () => {
    const { rerender } = render(<RunLogView events={tool} status="open" loaded />);
    fireEvent.click(screen.getByRole('button', { name: /Bash/ }));
    fireEvent.click(screen.getByRole('button', { name: 'Show all (20 lines)' }));
    rerender(<RunLogView events={[...tool, say(2)]} status="open" loaded />);
    expect(screen.getByLabelText('Output').textContent?.split('\n')).toHaveLength(20);
    expect(screen.getByText('message 2')).toBeTruthy();
  });

  it('stays at the bottom when the view is resized while following, and not once scrolled up', () => {
    const callbacks: ((entries: unknown[]) => void)[] = [];
    const resized = () => {
      for (const callback of callbacks) callback([]);
    };
    vi.stubGlobal(
      'ResizeObserver',
      class {
        constructor(callback: (entries: unknown[]) => void) {
          callbacks.push(callback);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    render(<RunLogView events={manyEvents(3)} status="open" loaded />);
    const scroller = screen.getByRole('log');
    metrics(scroller, { scrollHeight: 1000, clientHeight: 200 });
    // The composer grew or the keyboard opened: the view got shorter, the bottom moved.
    scroller.scrollTop = 600;
    resized();
    expect(scroller.scrollTop).toBe(1000);
    scroller.scrollTop = 100;
    fireEvent.scroll(scroller);
    resized();
    expect(scroller.scrollTop).toBe(100);
    vi.unstubAllGlobals();
  });

  const boundary = (seq: number, run: number, extra = {}): LogEvent => ({
    seq,
    kind: 'status',
    status: 'run_boundary',
    boundary: { workId: run, run, resumed: run > 1, stopped: false, exitCode: 0, ...extra },
  });

  it('draws a separator for each run with whether it resumed and how it ended', () => {
    render(
      <RunLogView
        events={[boundary(0, 1), say(1), boundary(10, 2, { exitCode: 1 }), say(11)]}
        status="ended"
        loaded
      />,
    );
    expect(screen.getByText(/Run 1 ·.*finished/)).toBeTruthy();
    expect(screen.getByText(/Run 2 · resumed ·.*failed \(exit code 1\)/)).toBeTruthy();
  });

  it('tells the newest run it is running while live, and how it ended once the end came', () => {
    const open = { exitCode: undefined };
    const events = [boundary(0, 1), say(1), boundary(10, 2, open), say(11)];
    const { rerender } = render(<RunLogView events={events} status="open" loaded live />);
    expect(screen.getByText(/Run 2 · resumed ·.*running/)).toBeTruthy();
    rerender(
      <RunLogView events={events} status="ended" loaded end={{ exitCode: 3, endedAt: 1 }} />,
    );
    expect(screen.getByText(/Run 2 · resumed ·.*failed \(exit code 3\)/)).toBeTruthy();
  });

  const used = {
    tokens: { input: 8000, output: 2000, cacheRead: 2300, cacheWrite: 0, thought: 0, total: 12300 },
    costs: [{ amount: 0.42, currency: 'USD' }],
    recordedAttempts: 1,
    unrecordedAttempts: 0,
  };

  it('puts the usage on the separator, and says so when an ended run recorded none', () => {
    const events = [boundary(0, 1, { usage: used }), say(1), boundary(10, 2), say(11)];
    render(<RunLogView events={events} status="ended" loaded />);
    expect(screen.getByText(/Run 1 ·.*12\.3K tokens · \$0\.42/)).toBeTruthy();
    expect(screen.getByText(/Run 2 · resumed ·.*Not recorded/)).toBeTruthy();
  });

  it('shows nothing about usage while a run is going until some is recorded', () => {
    const events = [boundary(0, 1, { exitCode: undefined }), say(1)];
    render(<RunLogView events={events} status="open" loaded live />);
    expect(screen.getByText(/Run 1 ·.*running/).textContent).not.toMatch(/Not recorded/);
  });

  it('takes the usage of the end frame onto the newest separator', () => {
    const events = [boundary(0, 1, { exitCode: undefined }), say(1)];
    const { rerender } = render(<RunLogView events={events} status="open" loaded live />);
    rerender(
      <RunLogView
        events={events}
        status="ended"
        loaded
        end={{ exitCode: 0, endedAt: 1, usage: used }}
      />,
    );
    expect(screen.getByText(/Run 1 ·.*finished ·.*12\.3K tokens · \$0\.42/)).toBeTruthy();
  });

  it('shows a control for the runs not loaded, and asks for them once', async () => {
    const load = vi.fn(async () => {});
    const { rerender } = render(
      <RunLogView events={[say(5)]} status="ended" loaded onLoadEarlier={load} />,
    );
    fireEvent.click(screen.getByRole('button', { name: 'Load earlier runs' }));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
    rerender(<RunLogView events={[say(5)]} status="ended" loaded />);
    expect(screen.queryByRole('button', { name: 'Load earlier runs' })).toBeNull();
  });

  it('says so when the card never ran', () => {
    render(<RunLogView events={[]} status="ended" loaded neverRan />);
    expect(screen.getByText('No run yet')).toBeTruthy();
  });
});

describe('RunLogView of an epic run', () => {
  it('shows a section for each card, and opens the work of one on request', () => {
    render(<RunLogView events={EPIC_EVENTS} status="open" loaded />);
    const sections = screen.getAllByRole('button', { name: /Card #/ });
    expect(sections.map((s) => s.textContent)).toEqual([
      expect.stringContaining('Card #12'),
      expect.stringContaining('Card #13'),
      expect.stringContaining('Card #14'),
    ]);
    expect(sections[0]?.textContent).toContain('Done');
    expect(sections[1]?.textContent).toContain('Failed');
    expect(sections[2]?.textContent).toContain('Working');
    // The subagent's work is folded: its words are not on the screen until the section is opened.
    expect(screen.queryByText('Reading the card and the table code.')).toBeNull();
    fireEvent.click(sections[0] as HTMLElement);
    expect(sections[0]?.getAttribute('aria-expanded')).toBe('true');
    expect(screen.getByText('Reading the card and the table code.')).toBeTruthy();
    fireEvent.click(sections[0] as HTMLElement);
    expect(screen.queryByText('Reading the card and the table code.')).toBeNull();
  });
});
