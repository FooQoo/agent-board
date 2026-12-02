import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BacklogBar } from '@/features/backlog/BacklogBar';
import { BacklogSheet } from '@/features/backlog/BacklogSheet';
import { DocsDialogView } from '@/features/docs/ui/shell/DocsDialogView';
import type { ArchivedTask } from '@/features/tasks/api/read';
import { ArchiveSwipeRow } from '@/pages/monitor/components/ArchiveSwipeRow';
import '@/shared/i18n';

afterEach(cleanup);

const PROJECT = '0f1e2d3c4b5a69788796a5b4c3d2e1f0';

const ARCHIVED_TASK = {
  id: 12,
  title: 'Archived work',
  taskStatus: 'done',
  assignee: 'ai',
  agentStatus: 'done',
  draft: null,
  epic: null,
  acceptance: { done: 0, total: 0 },
  acceptanceError: false,
  archivedAt: '2026-11-20T09:00:00Z',
} as unknown as ArchivedTask;

describe('backlog, archive swipe, and docs action spinners', () => {
  it('shows a spinner on BacklogBar and BacklogSheet while busy and keeps labels', () => {
    const { rerender: rerenderBar } = render(
      <BacklogBar action="send" count={2} busy={false} onCancel={vi.fn()} onSend={vi.fn()} />,
    );
    const barBtn = screen.getByRole('button', { name: 'Send to Todo (2)' }) as HTMLButtonElement;
    expect(barBtn.querySelector('.spinner-ui__icon')).toBeNull();
    rerenderBar(<BacklogBar action="send" count={2} busy onCancel={vi.fn()} onSend={vi.fn()} />);
    expect(barBtn.disabled).toBe(true);
    expect(barBtn.getAttribute('aria-busy')).toBe('true');
    expect(barBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
    cleanup();

    const { rerender: rerenderSheet } = render(
      <BacklogSheet
        action="archive"
        open
        count={3}
        busy={false}
        onCancel={vi.fn()}
        onSend={vi.fn()}
      />,
    );
    const sheetBtn = screen.getByRole('button', { name: 'Archive (3)' }) as HTMLButtonElement;
    expect(sheetBtn.querySelector('.spinner-ui__icon')).toBeNull();
    rerenderSheet(
      <BacklogSheet action="archive" open count={3} busy onCancel={vi.fn()} onSend={vi.fn()} />,
    );
    expect(sheetBtn.disabled).toBe(true);
    expect(sheetBtn.getAttribute('aria-busy')).toBe('true');
    expect(sheetBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
  });

  it('shows a spinner on phone archive swipe restore tile while busy', () => {
    const { rerender } = render(
      <ArchiveSwipeRow
        task={ARCHIVED_TASK}
        projectId={PROJECT}
        projectName="demo"
        revealed
        busy={false}
        onRevealChange={vi.fn()}
        onRestore={vi.fn()}
      />,
    );
    const swipeRestore = screen.getByRole('button', {
      name: 'Restore #12',
    }) as HTMLButtonElement;
    expect(swipeRestore.querySelector('.spinner-ui__icon')).toBeNull();
    rerender(
      <ArchiveSwipeRow
        task={ARCHIVED_TASK}
        projectId={PROJECT}
        projectName="demo"
        revealed
        busy
        onRevealChange={vi.fn()}
        onRestore={vi.fn()}
      />,
    );
    expect(swipeRestore.disabled).toBe(true);
    expect(swipeRestore.getAttribute('aria-busy')).toBe('true');
    expect(swipeRestore.querySelector('.spinner-ui__icon')).not.toBeNull();
  });

  it('shows a spinner on the Docs open-folder icon button while opening', () => {
    const { rerender } = render(
      <DocsDialogView
        status="ready"
        tree={[{ name: 'README.md', path: 'README.md', kind: 'file' }]}
        selectedPath="README.md"
        onSelectFile={vi.fn()}
        onOpenFolder={vi.fn()}
        openingFolder={false}
        listWidth={280}
        onResize={vi.fn()}
        onClose={vi.fn()}
        compact={false}
      />,
    );
    const folderBtn = screen.getByRole('button', { name: 'Open folder' }) as HTMLButtonElement;
    expect(folderBtn.querySelector('.spinner-ui__icon')).toBeNull();

    rerender(
      <DocsDialogView
        status="ready"
        tree={[{ name: 'README.md', path: 'README.md', kind: 'file' }]}
        selectedPath="README.md"
        onSelectFile={vi.fn()}
        onOpenFolder={vi.fn()}
        openingFolder
        listWidth={280}
        onResize={vi.fn()}
        onClose={vi.fn()}
        compact={false}
      />,
    );
    expect(folderBtn.disabled).toBe(true);
    expect(folderBtn.getAttribute('aria-busy')).toBe('true');
    expect(folderBtn.querySelector('.spinner-ui__icon')).not.toBeNull();
  });
});
