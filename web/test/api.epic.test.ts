import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { addEpicAttachments, deleteEpicAttachment, updateEpic } from '../src/app/api';
import { useEpicWrites } from '../src/features/epics/editor/epicApi';
import type { EditorAttachment } from '../src/shared/ui/editor/attachmentTypes';

const PROJECT = 'a1b2c3d4e5f60718293a4b5c6d7e8f90';
const EPIC = { id: 'FILE-SHARE', name: 'File share', color: '#7C3AED', draft: null };

function stubFetch(status: number, body: unknown) {
  const fetchMock = vi.fn(async (_url: string, _init?: RequestInit) => {
    return new Response(JSON.stringify(body), { status });
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

afterEach(() => vi.unstubAllGlobals());

function apiFor(changed: () => void = () => {}) {
  const { result } = renderHook(() => useEpicWrites(changed));
  return result.current(PROJECT, 'FILE-SHARE');
}

describe('epic writes', () => {
  it('patches only the given fields of the epic', async () => {
    const fetchMock = stubFetch(200, { epic: EPIC, changed: true });
    const result = await updateEpic(PROJECT, 'FILE-SHARE', { document: '## Goal' });
    expect(result.epic).toEqual(EPIC);
    const [url, init] = fetchMock.mock.calls[0] ?? [];
    expect(url).toBe(`/api/projects/${PROJECT}/epics/FILE-SHARE`);
    expect(init?.method).toBe('PATCH');
    expect(JSON.parse(String(init?.body))).toEqual({ document: '## Goal' });
  });

  it('saves the whole epic document as document, and its body as body', async () => {
    const fetchMock = stubFetch(200, { epic: EPIC, changed: true });
    const api = apiFor();
    await api.save({
      name: 'File share',
      color: '#7C3AED',
      document: '---\nwaves: [1]\n---\n## Goal',
    });
    await api.save({ name: 'File share', color: '#7C3AED', body: '## Goal', draft: null });
    const [first, second] = fetchMock.mock.calls;
    expect(JSON.parse(String(first?.[1]?.body))).toEqual({
      name: 'File share',
      color: '#7C3AED',
      document: '---\nwaves: [1]\n---\n## Goal',
    });
    expect(JSON.parse(String(second?.[1]?.body))).toEqual({
      name: 'File share',
      color: '#7C3AED',
      body: '## Goal',
      draft: null,
    });
  });

  it('enters a draft with draft and takes it back with a discard', async () => {
    const fetchMock = stubFetch(200, { epic: { ...EPIC, draft: 'human' } });
    const api = apiFor();
    expect((await api.enterDraft()).draft).toBe('human');
    await api.leaveDraft();
    const [first, second] = fetchMock.mock.calls;
    expect(first?.[1]?.method).toBe('PATCH');
    expect(JSON.parse(String(first?.[1]?.body))).toEqual({ draft: 'human' });
    expect(JSON.parse(String(second?.[1]?.body))).toEqual({ draft: null });
  });

  it('sends the new images as a multipart write with the IDs the screen made', async () => {
    const fetchMock = stubFetch(201, { epic: EPIC });
    const file = new File(['png'], 'shot.png', { type: 'image/png' });
    const attachment: EditorAttachment = {
      id: 'a'.repeat(32),
      name: 'shot.png',
      mediaType: 'image/png',
      size: 3,
      url: 'blob:x',
      source: 'local',
      file,
    };
    await addEpicAttachments(PROJECT, 'FILE-SHARE', [attachment], 'req-1');
    const [url, init] = fetchMock.mock.calls[0] ?? [];
    expect(url).toBe(`/api/projects/${PROJECT}/epics/FILE-SHARE/attachments`);
    expect(init?.method).toBe('POST');
    const form = init?.body as FormData;
    expect(JSON.parse(String(form.get('metadata')))).toEqual({
      requestId: 'req-1',
      attachments: [{ id: 'a'.repeat(32), name: 'shot.png' }],
    });
    expect(form.get('file')).toBeInstanceOf(File);
  });

  it('deletes one image of an epic', async () => {
    const fetchMock = stubFetch(200, { epic: EPIC });
    await deleteEpicAttachment(PROJECT, 'FILE-SHARE', 'b'.repeat(32));
    const [url, init] = fetchMock.mock.calls[0] ?? [];
    expect(url).toBe(`/api/projects/${PROJECT}/epics/FILE-SHARE/attachments/${'b'.repeat(32)}`);
    expect(init?.method).toBe('DELETE');
  });
});
