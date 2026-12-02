import { describe, expect, it } from 'vitest';
import type { Message } from '@/shared/data/api/contracts';
import { hiddenBySetAside, requestRemoval } from './settled';

const request = (turn: Message['turn'], plan?: Message['plan']): Message => ({
  id: 'Q-7',
  type: 'request',
  from: 'human',
  to: 'ai',
  turn,
  title: 'Q-7',
  createdAt: '2026-12-01T09:00:00Z',
  tasks: [],
  epicId: null,
  ...(plan ? { plan } : {}),
});

const plan = (state: 'planning' | 'done' | 'failed') =>
  ({ state, endedAt: null, cards: [], epicId: null, failure: null }) as unknown as Message['plan'];

describe('requestRemoval', () => {
  it('withdraws an open request, stops a plan that goes on, and only removes the rest', () => {
    expect(requestRemoval(request('ai'))).toBe('withdraw');
    expect(requestRemoval(request('ai', plan('planning')))).toBe('stop');
    expect(requestRemoval(request('human', plan('done')))).toBe('remove');
    expect(requestRemoval(request('human', plan('failed')))).toBe('remove');
    expect(requestRemoval(request(null))).toBe('remove');
  });

  it('hides a request set aside in any state, and an open question never', () => {
    const aside = new Set(['Q-7']);
    expect(hiddenBySetAside(request('ai', plan('planning')), aside)).toBe(true);
    expect(hiddenBySetAside(request('ai'), new Set())).toBe(false);
    const open = { ...request('human'), type: 'question', from: 'ai', to: 'human' } as Message;
    expect(hiddenBySetAside(open, aside)).toBe(false);
  });
});
