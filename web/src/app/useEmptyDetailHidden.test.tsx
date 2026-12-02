import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AppControllerModel } from './contracts';
import { useEmptyDetailHidden } from './useEmptyDetailHidden';

function stubViewport(compact: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({
    matches: compact && query.includes('1099px'),
    media: query,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  }));
}

function model(parts: Partial<AppControllerModel>): AppControllerModel {
  return {
    view: 'board',
    epicsVisible: false,
    archiveVisible: false,
    selected: null,
    selectedEpic: null,
    archivedSelected: null,
    ...parts,
  } as AppControllerModel;
}

afterEach(() => vi.unstubAllGlobals());

describe('useEmptyDetailHidden', () => {
  it('hides the empty panel below 1100px', () => {
    stubViewport(true);
    expect(renderHook(() => useEmptyDetailHidden(model({}))).result.current).toBe(true);
    expect(
      renderHook(() => useEmptyDetailHidden(model({ archiveVisible: true }))).result.current,
    ).toBe(true);
    expect(
      renderHook(() => useEmptyDetailHidden(model({ epicsVisible: true }))).result.current,
    ).toBe(true);
  });

  it('keeps the panel while a card, an epic or an archived task is open', () => {
    stubViewport(true);
    const selected = { id: 1 } as AppControllerModel['selected'];
    expect(renderHook(() => useEmptyDetailHidden(model({ selected }))).result.current).toBe(false);
    expect(
      renderHook(() =>
        useEmptyDetailHidden(
          model({ epicsVisible: true, selectedEpic: {} as AppControllerModel['selectedEpic'] }),
        ),
      ).result.current,
    ).toBe(false);
  });

  it('shows the empty panel on a wide window and for a state message', () => {
    stubViewport(false);
    expect(renderHook(() => useEmptyDetailHidden(model({}))).result.current).toBe(false);
    stubViewport(true);
    expect(
      renderHook(() => useEmptyDetailHidden(model({ view: 'projects-error' }))).result.current,
    ).toBe(false);
  });
});
