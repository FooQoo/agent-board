import { describe, expect, it } from 'vitest';
import {
  NO_ITEMS,
  buildConversation,
  extendConversation,
  isAgentWorking,
} from './conversationModel';
import type { LogEvent } from './runLogModel';

const text = (seq: number, body = `t${seq}`): LogEvent => ({
  seq,
  kind: 'assistant_text',
  text: body,
});
const call = (seq: number, id: string): LogEvent => ({
  seq,
  kind: 'tool_call',
  tool: { id, name: 'Bash', input: 'ls', inputTruncated: false },
});
const result = (seq: number, toolId: string, isError = false): LogEvent => ({
  seq,
  kind: 'tool_result',
  result: { toolId, output: 'ok', truncated: false, totalBytes: 2, isError },
});
const status = (seq: number, value: NonNullable<LogEvent['status']>): LogEvent => ({
  seq,
  kind: 'status',
  status: value,
});
const note = (seq: number, noteId?: string): LogEvent => ({
  seq,
  kind: 'user_note',
  text: `n${seq}`,
  noteId,
});

describe('buildConversation', () => {
  it('merges consecutive assistant text into one message', () => {
    const items = buildConversation([text(0, 'a'), text(1, 'b'), note(2), text(3, 'c')]);
    expect(items.map((i) => i.type)).toEqual(['message', 'note', 'message']);
    const first = items[0];
    expect(first?.type === 'message' && first.text).toBe('a\n\nb');
    expect(first?.type === 'message' && first.lastSeq).toBe(1);
    expect(items[0]?.key).toBe(0);
  });

  it('groups consecutive tool calls and pairs each result with its call', () => {
    const items = buildConversation([
      text(0),
      call(1, 'a'),
      call(2, 'b'),
      result(3, 'b'),
      result(4, 'a', true),
      text(5),
    ]);
    expect(items.map((i) => i.type)).toEqual(['message', 'tools', 'message']);
    const group = items[1];
    if (group?.type !== 'tools') throw new Error('a tool group');
    expect(group.entries.map((e) => [e.call?.seq, e.result?.seq])).toEqual([
      [1, 4],
      [2, 3],
    ]);
    expect(group.hasError).toBe(true);
  });

  it('keeps an orphan result in the group and a group without errors unmarked', () => {
    const items = buildConversation([result(0, 'gone'), call(1, 'a'), result(2, 'a')]);
    expect(items.map((i) => i.type)).toEqual(['tools']);
    const group = items[0];
    expect(group?.type === 'tools' && group.entries).toHaveLength(2);
    expect(group?.type === 'tools' && group.hasError).toBe(false);
  });

  it('shows notes with their id and status lines, but not the turn markers', () => {
    const items = buildConversation([
      status(0, 'started'),
      status(1, 'turn_started'),
      text(2),
      status(3, 'turn_ended'),
      note(4, 'Q-9'),
      status(5, 'error'),
    ]);
    expect(items.map((i) => i.type)).toEqual(['status', 'message', 'note', 'status']);
    const n = items[2];
    expect(n?.type === 'note' && n.noteId).toBe('Q-9');
  });
});

describe('extendConversation', () => {
  it('keeps every item but the last as it was, and does not change the earlier state', () => {
    const first = [text(0), note(1), call(2, 'a'), text(3)];
    const before = extendConversation(NO_ITEMS, first);
    const grown = [...first, text(4), call(5, 'b')];
    const after = extendConversation(before, grown);
    expect(after.items[0]).toBe(before.items[0]);
    expect(after.items[1]).toBe(before.items[1]);
    expect(after.items[2]).toBe(before.items[2]);
    expect(after.items[3]).not.toBe(before.items[3]);
    const old = before.items[3];
    expect(old?.type === 'message' && old.text).toBe('t3');
    expect(after.items.map((i) => i.type)).toEqual([
      'message',
      'note',
      'tools',
      'message',
      'tools',
    ]);
  });

  it('gives only the group of a late result a new object', () => {
    const first = [call(0, 'a'), text(1), call(2, 'b')];
    const before = extendConversation(NO_ITEMS, first);
    const after = extendConversation(before, [...first, result(3, 'a', true)]);
    expect(after.items[1]).toBe(before.items[1]);
    expect(after.items[2]).toBe(before.items[2]);
    expect(after.items[0]).not.toBe(before.items[0]);
    const group = after.items[0];
    expect(group?.type === 'tools' && group.hasError).toBe(true);
  });

  it('builds again when the events are not an extension of the ones held', () => {
    const before = extendConversation(NO_ITEMS, [text(0), note(1)]);
    const after = extendConversation(before, [text(5), text(6)]);
    expect(after.items.map((i) => i.key)).toEqual([5]);
  });

  it('gives the same items whether the events arrive in steps or at once', () => {
    const events: LogEvent[] = [];
    for (let i = 0; i < 400; i++) {
      const seq = events.length;
      switch (i % 7) {
        case 1:
          events.push(call(seq, `c${i}`));
          break;
        case 2:
          events.push(call(seq, `d${i}`));
          break;
        case 3:
          events.push(result(seq, `d${i - 1}`, i % 3 === 0));
          break;
        case 4:
          events.push(result(seq, `c${i - 3}`));
          break;
        case 5:
          events.push(i % 2 ? note(seq, `Q-${i}`) : status(seq, 'turn_ended'));
          break;
        default:
          events.push(text(seq));
      }
    }
    let state = NO_ITEMS;
    for (let n = 1; n <= events.length; n += 1 + (n % 5)) {
      state = extendConversation(state, events.slice(0, n));
    }
    state = extendConversation(state, events);
    expect(state.items).toEqual(buildConversation(events));
  });

  it('builds 5,000 events quickly, and one more event touches only the last item', () => {
    const events: LogEvent[] = [];
    for (let i = 0; i < 5000; i++) {
      const at = events.length;
      if (i % 3 === 0) events.push(text(at));
      else if (i % 3 === 1) events.push(call(at, `k${i}`));
      else events.push(result(at, `k${i - 1}`));
    }
    const started = performance.now();
    const state = extendConversation(NO_ITEMS, events);
    expect(performance.now() - started).toBeLessThan(250);
    expect(state.items.length).toBeLessThan(events.length);
    const more = extendConversation(state, [...events, note(events.length)]);
    expect(more.items.length).toBe(state.items.length + 1);
    for (let i = 0; i < state.items.length; i++) expect(more.items[i]).toBe(state.items[i]);
  });
});

describe('isAgentWorking', () => {
  it('is false when the run is not live', () => {
    expect(isAgentWorking([text(0)], false)).toBe(false);
  });

  it('is true while a turn runs and false once it ends', () => {
    expect(isAgentWorking([], true)).toBe(true);
    expect(isAgentWorking([status(0, 'turn_started'), text(1)], true)).toBe(true);
    expect(isAgentWorking([text(0), status(1, 'turn_ended')], true)).toBe(false);
    expect(isAgentWorking([text(0), status(1, 'ended')], true)).toBe(false);
  });

  it('is true when the last event is a delivered note', () => {
    expect(isAgentWorking([text(0), status(1, 'turn_ended'), note(2)], true)).toBe(true);
  });
});

describe('runs of one card', () => {
  const boundary = (seq: number, run: number): LogEvent => ({
    seq,
    kind: 'status',
    status: 'run_boundary',
    boundary: { workId: run, run, resumed: run > 1, stopped: false, exitCode: 0 },
  });

  it('makes a separator item of each run boundary, in order with the messages', () => {
    const items = buildConversation([boundary(0, 1), text(1), boundary(10, 2), text(11)]);
    expect(items.map((item) => item.type)).toEqual(['run', 'message', 'run', 'message']);
    expect(items.map((item) => item.key)).toEqual([0, 1, 10, 11]);
  });

  it('does not join the messages on either side of a boundary', () => {
    const items = buildConversation([text(1), boundary(10, 2), text(11)]);
    expect(items.map((item) => item.type)).toEqual(['message', 'run', 'message']);
  });

  it('adds a new run to the items already built and keeps every earlier item', () => {
    const [one, said] = [boundary(0, 1), text(1)] as [LogEvent, LogEvent];
    const first = extendConversation(NO_ITEMS, [one, said]);
    const second = extendConversation(first, [one, said, boundary(10, 2), text(11)]);
    expect(second.items.length).toBe(4);
    expect(second.items[0]).toBe(first.items[0]);
    expect(second.items[1]).toBe(first.items[1]);
  });

  it('builds again when earlier runs are put in front', () => {
    const first = extendConversation(NO_ITEMS, [boundary(10, 2), text(11)]);
    const second = extendConversation(first, [boundary(0, 1), text(1), boundary(10, 2), text(11)]);
    expect(second.items.map((item) => item.key)).toEqual([0, 1, 10, 11]);
  });
});

describe('a subagent in the conversation', () => {
  const agent = (seq: number, id: string): LogEvent => ({
    seq,
    kind: 'tool_call',
    tool: {
      id,
      name: 'Agent',
      input: 'Card #5: do it',
      inputTruncated: false,
      subagent: true,
      cardId: 5,
    },
  });
  const nested = (event: LogEvent, parent: string): LogEvent => ({
    ...event,
    parentToolId: parent,
  });

  it('folds what the subagent does under its call and closes it with the call result', () => {
    const items = buildConversation([
      text(0),
      agent(1, 'a'),
      nested(text(2, 'inside'), 'a'),
      nested(call(3, 'b'), 'a'),
      nested(result(4, 'b'), 'a'),
      result(5, 'a'),
      text(6, 'after'),
    ]);
    expect(items.map((i) => i.type)).toEqual(['message', 'subagent', 'message']);
    const section = items[1];
    expect(section?.type === 'subagent' && section.nested.map((e) => e.seq)).toEqual([2, 3, 4]);
    expect(section?.type === 'subagent' && section.result?.seq).toBe(5);
    expect(section?.type === 'subagent' && section.call.tool?.cardId).toBe(5);
  });

  it('keeps one section for each card, in order, and a call with no result open', () => {
    const items = buildConversation([
      agent(0, 'a'),
      result(1, 'a'),
      agent(2, 'c'),
      nested(text(3), 'c'),
    ]);
    const sections = items.filter((i) => i.type === 'subagent');
    expect(sections).toHaveLength(2);
    expect(sections[0]?.type === 'subagent' && sections[0].result).not.toBeNull();
    expect(sections[1]?.type === 'subagent' && sections[1].result).toBeNull();
  });

  it('leaves the events of a subagent whose call is not held in the conversation', () => {
    const items = buildConversation([nested(text(0, 'orphan'), 'gone'), text(1, 'next')]);
    expect(items.map((i) => i.type)).toEqual(['message']);
  });

  it('builds on from the previous items as events arrive', () => {
    const first = [agent(0, 'a'), nested(text(1), 'a')];
    const before = extendConversation(NO_ITEMS, first);
    const after = extendConversation(before, [...first, nested(text(2), 'a'), result(3, 'a')]);
    const section = after.items[0];
    expect(section?.type === 'subagent' && section.nested).toHaveLength(2);
    expect(section?.type === 'subagent' && section.result?.seq).toBe(3);
    const earlier = before.items[0];
    expect(earlier?.type === 'subagent' && earlier.nested).toHaveLength(1);
  });
});
