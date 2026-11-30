import { describe, expect, it } from 'vitest';
import { brainstormLabel, parseMessageDetail } from './messages';

const question = (extra: Record<string, unknown>) => ({
  question: { id: 'Q-1', body: 'Who reads this?', status: 'open', ...extra },
});

describe('parseMessageDetail brainstorm', () => {
  it('reads the target a brainstorm question is about', () => {
    expect(
      parseMessageDetail(question({ brainstorm: { type: 'task', id: '680' } })).brainstorm,
    ).toEqual({ type: 'task', id: '680' });
  });

  it('is null for an ordinary question or a target it cannot read', () => {
    expect(parseMessageDetail(question({ brainstorm: null })).brainstorm).toBeNull();
    expect(parseMessageDetail(question({})).brainstorm).toBeNull();
    expect(
      parseMessageDetail(question({ brainstorm: { type: 'other', id: '1' } })).brainstorm,
    ).toBeNull();
  });
});

describe('parseMessageDetail urgent', () => {
  it('reads the reason of an urgent question', () => {
    expect(parseMessageDetail(question({ urgent: 'Deletes the data.' })).urgent).toBe(
      'Deletes the data.',
    );
  });

  it('is null for an ordinary question', () => {
    expect(parseMessageDetail(question({ urgent: null })).urgent).toBeNull();
    expect(parseMessageDetail(question({})).urgent).toBeNull();
  });
});

describe('parseMessageDetail delivery', () => {
  const request = (extra: Record<string, unknown>) => ({
    request: { id: 'Q-2', body: 'Use the short wording', status: 'open', ...extra },
  });

  it('reads how far a note for a card has come', () => {
    for (const state of ['pending', 'delivered', 'acknowledged']) {
      expect(parseMessageDetail(request({ delivery: { state, way: 'live' } })).delivery).toBe(
        state,
      );
    }
  });

  it('is null for a request with no card or a state it cannot read', () => {
    expect(parseMessageDetail(request({ delivery: null })).delivery).toBeNull();
    expect(parseMessageDetail(request({})).delivery).toBeNull();
    expect(parseMessageDetail(request({ delivery: { state: 'lost' } })).delivery).toBeNull();
  });
});

describe('brainstormLabel', () => {
  it('names a task by number and an epic by ID', () => {
    expect(brainstormLabel({ type: 'task', id: '680' })).toBe('#680');
    expect(brainstormLabel({ type: 'epic', id: 'INTERACTION-MODES' })).toBe('INTERACTION-MODES');
  });
});

describe('parseMessageDetail approval', () => {
  const approval = {
    tool: 'claude-code',
    workingFolder: '/work/shop-app',
    sessionLabel: 'claude-code 4242 ab12',
    phrase: 'amber-birch-cedar',
    expiresAt: '2026-11-30T09:10:00Z',
  };

  it('reads what a person decides when a chat asks to manage the board', () => {
    expect(parseMessageDetail(question({ approval })).approval).toEqual(approval);
  });

  it('is null for an ordinary question or an approval it cannot read', () => {
    expect(parseMessageDetail(question({})).approval).toBeNull();
    expect(parseMessageDetail(question({ approval: { tool: 'codex' } })).approval).toBeNull();
  });
});
