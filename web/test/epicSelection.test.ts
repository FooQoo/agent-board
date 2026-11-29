import { describe, expect, it } from 'vitest';
import {
  groupByEpic,
  groupState,
  movedMessage,
  movingIds,
  pickedEpics,
  toggleGroup,
} from '../src/features/backlog/epicSelection';

const hotl = { id: 'HOTL', color: '#0a7' };
const login = { id: 'LOGIN', color: '#a07' };
const cards = [
  { id: 1, epic: hotl, draft: null },
  { id: 2, epic: null, draft: null },
  { id: 3, epic: login, draft: null },
  { id: 4, epic: hotl, draft: null },
  { id: 5, epic: hotl, draft: 'human' as const },
  { id: 6, epic: null, draft: null },
];
const read = (card: (typeof cards)[number]) => card;

// The test calls the real i18n of the app for the sentences.
const { i18n } = await import('../src/shared/i18n');

describe('groupByEpic', () => {
  it('groups by epic in the order they first appear and puts the cards without an epic last', () => {
    const groups = groupByEpic(cards, read);
    expect(groups.map((g) => [g.key, g.items.map((c) => c.id)])).toEqual([
      ['HOTL', [1, 4, 5]],
      ['LOGIN', [3]],
      [null, [2, 6]],
    ]);
    expect(groups[0]?.color).toBe('#0a7');
    expect(groups[2]?.color).toBeNull();
  });

  it('is none, some, or all as the picked cards cover the group', () => {
    const [group] = groupByEpic(cards, read);
    if (!group) throw new Error('no group');
    expect(groupState(group, read, new Set())).toBe('none');
    expect(groupState(group, read, new Set([1]))).toBe('some');
    expect(groupState(group, read, new Set([1, 4, 5]))).toBe('all');
  });

  it('picks the whole group, and clears it when it was whole', () => {
    const [group] = groupByEpic(cards, read);
    if (!group) throw new Error('no group');
    expect(toggleGroup(group, read, new Set([1])).sort()).toEqual([1, 4, 5]);
    expect(toggleGroup(group, read, new Set([1, 4, 5, 2]))).toEqual([2]);
  });
});

describe('movingIds', () => {
  it('adds the other Backlog cards of the picked cards epics', () => {
    expect(movingIds(cards, [1])).toEqual([1, 4]);
    expect(movingIds(cards, [1, 3])).toEqual([1, 3, 4]);
  });

  it('moves a card without an epic alone, and never brings a draft card along', () => {
    expect(movingIds(cards, [2])).toEqual([2]);
    expect(movingIds(cards, [5])).toEqual([1, 4, 5]);
  });
});

describe('pickedEpics', () => {
  it('lists the epics that have a picked card once each, in the order of the lane', () => {
    expect(pickedEpics(cards, [4, 3, 2])).toEqual(['LOGIN', 'HOTL']);
    expect(pickedEpics(cards, [2, 6])).toEqual([]);
  });
});

describe('movedMessage', () => {
  const t = i18n.t.bind(i18n);

  it('names one epic', async () => {
    await i18n.changeLanguage('en');
    expect(movedMessage(t, { total: 4, epics: [{ epicId: 'HOTL', count: 4 }] })).toBe(
      'Epic HOTL: 4 cards moved to Todo',
    );
    expect(movedMessage(t, { total: 1, epics: [{ epicId: 'HOTL', count: 1 }] })).toBe(
      'Epic HOTL: 1 card moved to Todo',
    );
  });

  it('names two epics, and counts the rest from three', async () => {
    await i18n.changeLanguage('en');
    expect(
      movedMessage(t, {
        total: 6,
        epics: [
          { epicId: 'HOTL', count: 4 },
          { epicId: 'LOGIN', count: 2 },
        ],
      }),
    ).toBe('6 cards moved to Todo (HOTL 4 cards, LOGIN 2 cards)');
    const four = ['HOTL', 'A', 'B', 'C'].map((epicId, i) => ({ epicId, count: i === 0 ? 4 : 2 }));
    expect(movedMessage(t, { total: 10, epics: four })).toBe(
      '10 cards moved to Todo (HOTL 4 cards, and 3 more epics)',
    );
    await i18n.changeLanguage('ja');
    expect(movedMessage(t, { total: 10, epics: four })).toBe(
      '10 枚を Todo に移動しました（HOTL 4 枚、ほか 3 エピック）',
    );
    expect(movedMessage(t, { total: 4, epics: [{ epicId: 'HOTL', count: 4 }] })).toBe(
      'エピック HOTL: 4 枚を Todo に移動しました',
    );
    await i18n.changeLanguage('en');
  });

  it('says nothing when no epic took part, and counts the cards without an epic', async () => {
    await i18n.changeLanguage('en');
    expect(movedMessage(t, { total: 2, epics: [] })).toBeNull();
    expect(movedMessage(t, { total: 5, epics: [{ epicId: 'HOTL', count: 3 }] })).toBe(
      '5 cards moved to Todo (HOTL 3 cards, No epic 2 cards)',
    );
  });
});
