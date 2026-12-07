import { describe, expect, it } from 'vitest';
import type { Message } from '@/shared/data/api/contracts';
import { parseSummary } from '@/shared/data/api/parse';
import { countMessages, firstQuestionOfTask, parseMessageDetail } from './messages';

const message = (id: string, extra: Partial<Message> = {}): Message => ({
  id,
  type: 'question',
  from: 'ai',
  to: 'human',
  turn: 'human',
  title: 'A title',
  createdAt: '2026-11-17T09:00:00.000Z',
  tasks: [14],
  epicId: null,
  ...extra,
});

describe('a notice among the messages', () => {
  it('is not counted as a question waiting for you', () => {
    const list = [message('Q-1'), message('Q-2', { notice: true }), message('Q-3')];
    expect(countMessages(list)).toEqual({ fromAi: 2, fromYou: 0 });
  });

  it('is not the question a card waits on', () => {
    const list = [message('Q-2', { notice: true }), message('Q-3')];
    expect(firstQuestionOfTask(list, 14)?.id).toBe('Q-3');
    expect(firstQuestionOfTask([message('Q-2', { notice: true })], 14)).toBeNull();
  });
});

describe('parseMessageDetail notice', () => {
  const question = (extra: Record<string, unknown>) => ({
    question: { id: 'Q-1', body: 'I chose the smaller plan.', status: 'open', ...extra },
  });

  it('reads a notice and defaults to a decision', () => {
    expect(parseMessageDetail(question({ notice: true })).notice).toBe(true);
    expect(parseMessageDetail(question({ notice: false })).notice).toBe(false);
    expect(parseMessageDetail(question({})).notice).toBe(false);
  });
});

describe('the Summary reads the notice mark of a message', () => {
  it('keeps it optional and refuses a value that is not a boolean', () => {
    const base = {
      project: { id: 'p', name: 'P', versions: [], releaseVersion: null },
      version: 'v1',
      tasks: [],
      epics: [],
      problems: [],
      questions: [],
    };
    const wire = (notice: unknown) => ({
      ...base,
      messages: [
        {
          id: 'Q-1',
          type: 'question',
          from: 'ai',
          to: 'human',
          turn: 'human',
          title: 'A title',
          createdAt: '2026-11-17T09:00:00.000Z',
          tasks: [],
          epicId: null,
          ...(notice === undefined ? {} : { notice }),
        },
      ],
    });
    expect(parseSummary(wire(true)).messages?.[0]?.notice).toBe(true);
    expect(parseSummary(wire(undefined)).messages?.[0]?.notice).toBeUndefined();
    expect(() => parseSummary(wire('yes'))).toThrow();
  });
});
