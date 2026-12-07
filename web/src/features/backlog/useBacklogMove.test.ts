import { act, renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { ProjectId } from '../../shared/model/types';
import { useBacklogMove } from './useBacklogMove';

const sendTask = vi.hoisted(() => vi.fn());
vi.mock('./send', async (original) => ({
  ...(await original<typeof import('./send')>()),
  sendTask,
}));

describe('useBacklogMove', () => {
  it('ignores a second drop of a card still on its way, so its refusal cannot take the card back', async () => {
    sendTask.mockImplementation(() => new Promise(() => {}));
    const revert = vi.fn();
    const { result } = renderHook(() =>
      useBacklogMove('a'.repeat(32) as ProjectId, [], {
        apply: () => {},
        settle: () => {},
        revert,
        onDone: () => {},
        refusal: () => 'refused',
      }),
    );
    await act(async () => {
      result.current.request(1, 'doing');
      result.current.request(1, 'doing');
    });
    expect(sendTask).toHaveBeenCalledTimes(1);
    expect(revert).not.toHaveBeenCalled();
  });
});
