import { act, renderHook } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const api = vi.hoisted(() => ({ updateEpic: vi.fn(), deleteEpic: vi.fn() }));
vi.mock('../../src/features/epics/api', async (importOriginal) => ({
  ...(await importOriginal<object>()),
  updateEpic: api.updateEpic,
  deleteEpic: api.deleteEpic,
}));

import { useEpicWrites } from '../../src/features/epics/editor/epicApi';
import { HttpError } from '../../src/shared/api/errors';

beforeEach(() => vi.resetAllMocks());

describe('useEpicWrites', () => {
  it('reads the project again after a write that went through, not after a refusal', async () => {
    const changed = vi.fn();
    api.updateEpic.mockResolvedValueOnce({ epic: {} });
    api.deleteEpic.mockRejectedValueOnce(new HttpError('in use', 409, 'epic_in_use'));
    const { result } = renderHook(() => useEpicWrites(changed));
    const epic = result.current('p', 'E');
    await act(() => epic.saveWaves([[1]]));
    expect(api.updateEpic).toHaveBeenCalledWith('p', 'E', { waves: [[1]] });
    expect(changed).toHaveBeenCalledWith('p');
    await expect(act(() => epic.remove())).rejects.toMatchObject({
      message: 'in use',
      code: 'epic_in_use',
    });
    expect(changed).toHaveBeenCalledTimes(1);
  });
});
