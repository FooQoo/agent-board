import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { renderDetail } from '../renderDetail';
import { EpicDetailPanel } from '../../src/pages/epics/ui/EpicDetailPanel';
import { EpicList, type EpicListProps } from '../../src/pages/epics/ui/EpicList';
import { selectLocale } from '../../src/shared/i18n';
import { useProjectSession } from '../../src/app/model/useProjectSession';
import type { Epic, EpicTaskCounts } from '../../src/shared/api/contracts';
import { PROJECT_A, PROJECT_B } from '../fixtures';

beforeEach(() => selectLocale('en'));

function epic(id: string, overrides: Partial<Epic> = {}): Epic {
  return {
    id,
    name: `${id} name`,
    color: '#3366CC',
    draft: null,
    document: '',
    body: '',
    waves: [],
    wavesError: false,
    attachments: [],
    createdAt: '2026-10-01T00:00:00Z',
    updatedAt: '2026-10-01T00:00:00Z',
    ...overrides,
  };
}

const counts = (todo: number, doing: number, done: number, archived: number): EpicTaskCounts => ({
  backlog: 0,
  todo,
  doing,
  done,
  archived,
  total: todo + doing + done + archived,
});

function renderList(props: Partial<EpicListProps> = {}) {
  const onSelect = vi.fn();
  const onRetry = vi.fn();
  render(
    <EpicList
      epics={[epic('BUG'), epic('ENHANCEMENT')]}
      counts={{ BUG: counts(2, 1, 0, 3), ENHANCEMENT: counts(0, 0, 0, 0) }}
      status="ready"
      fetchFailed={false}
      selectedId={null}
      onSelect={onSelect}
      onRetry={onRetry}
      {...props}
    />,
  );
  return { onSelect, onRetry };
}

describe('EpicList', () => {
  it('defers a project change until the epic delete confirmation is cancelled', async () => {
    function ProtectedDetails({ requested }: { requested: string }) {
      const { session, operations } = useProjectSession(requested);
      return (
        <>
          <output data-testid="active-project">{session.activeProjectId}</output>
          <EpicDetailPanel
            projectId={PROJECT_A.id}
            epic={epic('FILE-SHARE')}
            onEdit={() => {}}
            onDelete={async () => {}}
            onClose={() => {}}
            operations={operations}
          />
        </>
      );
    }
    const { rerender } = renderDetail(<ProtectedDetails requested={PROJECT_A.id} />);
    await userEvent.click(screen.getByRole('button', { name: 'Delete epic' }));
    rerender(<ProtectedDetails requested={PROJECT_B.id} />);
    expect(screen.getByTestId('active-project').textContent).toBe(PROJECT_A.id);
    expect(screen.getByRole('group')).toBeTruthy();
    await userEvent.click(
      within(screen.getByRole('group')).getByRole('button', { name: 'Cancel' }),
    );
    await waitFor(() =>
      expect(screen.getByTestId('active-project').textContent).toBe(PROJECT_B.id),
    );
  });

  it('shows each epic with its four counts in lane order and its total', () => {
    renderList();
    const bug = screen.getByRole('button', { name: /BUG/ });
    const group = within(bug).getByRole('group', { name: 'Tasks by state' });
    expect(within(group).getByText('Todo').nextElementSibling?.textContent).toBe('2');
    expect(within(group).getByText('Doing').nextElementSibling?.textContent).toBe('1');
    expect(within(group).getByText('Done').nextElementSibling?.textContent).toBe('0');
    expect(within(group).getByText('Archived').nextElementSibling?.textContent).toBe('3');
    expect(within(bug).getByText('Total 6 tasks')).toBeTruthy();
    expect(
      within(screen.getByRole('button', { name: /ENHANCEMENT/ })).getByText('Total 0 tasks'),
    ).toBeTruthy();
  });

  it('selects an epic and deselects it when the same row is pressed again', async () => {
    const { onSelect } = renderList({ selectedId: 'BUG' });
    expect(screen.getByRole('button', { name: /BUG/ }).getAttribute('aria-pressed')).toBe('true');
    await userEvent.click(screen.getByRole('button', { name: /BUG/ }));
    expect(onSelect).toHaveBeenLastCalledWith(null);
    await userEvent.click(screen.getByRole('button', { name: /ENHANCEMENT/ }));
    expect(onSelect).toHaveBeenLastCalledWith('ENHANCEMENT');
  });

  it('moves focus back to the row when its details close', () => {
    const props: EpicListProps = {
      epics: [epic('BUG'), epic('ENHANCEMENT')],
      counts: { BUG: counts(2, 1, 0, 3), ENHANCEMENT: counts(0, 0, 0, 0) },
      status: 'ready',
      fetchFailed: false,
      selectedId: 'BUG',
      onSelect: vi.fn(),
      onRetry: vi.fn(),
    };
    const { rerender } = render(<EpicList {...props} />);
    rerender(<EpicList {...props} selectedId={null} />);
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /BUG/ }));
  });

  it('keeps a missing count as a dash rather than zero', () => {
    renderList({ counts: { BUG: counts(1, 0, 0, 0) } });
    const enhancement = screen.getByRole('button', { name: /ENHANCEMENT/ });
    expect(within(enhancement).getAllByText('—')).toHaveLength(2);
    expect(enhancement.textContent).not.toContain('0');
  });

  it('shows the loading state, a load failure with retry, and a refresh failure beside the rows', async () => {
    renderList({ status: 'loading', epics: undefined });
    expect(screen.getByRole('status', { name: 'Loading…' })).toBeTruthy();

    const { onRetry } = renderList({ status: 'error', epics: undefined });
    expect(screen.getByRole('alert').textContent).toContain('Could not load the epics.');
    await userEvent.click(screen.getByRole('button', { name: 'Retry' }));
    expect(onRetry).toHaveBeenCalled();

    renderList({ fetchFailed: true });
    expect(screen.getByText('Could not refresh the epics.')).toBeTruthy();
  });

  it('shows a draft box with Finalize for a draft epic and calls onFinalize', async () => {
    const onFinalize = vi.fn(async () => {});
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { draft: 'human', body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onFinalize={onFinalize}
        onClose={() => {}}
      />,
    );
    expect(
      screen.getByText('Agents cannot change this epic. Once you finalize it, they can.'),
    ).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: 'Finalize' }));
    expect(onFinalize).toHaveBeenCalledTimes(1);
  });

  it('says the finalize failed and keeps the button when onFinalize rejects', async () => {
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { draft: 'human', body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onFinalize={async () => {
          throw new Error('offline');
        }}
        onClose={() => {}}
      />,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Finalize' }));
    expect(await screen.findByRole('alert')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Finalize' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });

  it('shows no draft box for an epic that is not a draft', () => {
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onFinalize={async () => {}}
        onClose={() => {}}
      />,
    );
    expect(screen.queryByRole('button', { name: 'Finalize' })).toBeNull();
  });

  it('asks before deleting and deletes after confirmation', async () => {
    const onDelete = vi.fn(async () => {});
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('FILE-SHARE', { body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={onDelete}
        onClose={() => {}}
      />,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Delete epic' }));
    expect(onDelete).not.toHaveBeenCalled();
    await userEvent.click(
      within(screen.getByRole('group')).getByRole('button', { name: 'Delete epic' }),
    );
    expect(onDelete).toHaveBeenCalledTimes(1);
  });

  it.each(['BUG', 'ENHANCEMENT'])('offers no delete for the %s epic but keeps its edit', (id) => {
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic(id)}
        onEdit={() => {}}
        onDelete={async () => {}}
        onClose={() => {}}
      />,
    );
    expect(screen.queryByRole('button', { name: 'Delete epic' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Edit epic' })).toBeTruthy();
  });

  it('keeps the question open and says why when the delete is refused', async () => {
    const { WriteError } = await import('../../src/shared/api/writeErrors');
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('FILE-SHARE', { body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={async () => {
          throw new WriteError('refused', 409, 'epic_in_use');
        }}
        onClose={() => {}}
      />,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Delete epic' }));
    await userEvent.click(
      within(screen.getByRole('group')).getByRole('button', { name: 'Delete epic' }),
    );
    expect((await screen.findByRole('alert')).textContent).toContain('A task still uses this epic');
  });

  it('marks a draft epic with the Draft label and leaves the others unmarked', () => {
    renderList({ epics: [epic('BUG'), epic('DRAFTY', { draft: 'human' })] });
    expect(within(screen.getByRole('button', { name: /DRAFTY/ })).getByText('Draft')).toBeTruthy();
    expect(within(screen.getByRole('button', { name: /BUG/ })).queryByText('Draft')).toBeNull();
  });

  it('shows the empty state when there are no epics', () => {
    renderList({ epics: [], counts: {} });
    expect(screen.getByText('No epics yet')).toBeTruthy();
    expect(screen.queryByRole('list', { name: 'Epics in this project' })).toBeNull();
  });
});

describe('EpicDetailPanel', () => {
  it('shows the label, name, and details, and offers edit and close', async () => {
    const onEdit = vi.fn();
    const onClose = vi.fn();
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { name: 'Bugs', body: '## Goal\n\nFix it.' })}
        onEdit={onEdit}
        onDelete={async () => {}}
        onClose={onClose}
      />,
    );
    expect(screen.getByRole('heading', { level: 2, name: 'Bugs' })).toBeTruthy();
    expect(await screen.findByText('Fix it.')).toBeTruthy();
    expect(screen.queryByText('No epic details yet')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Edit epic' }));
    expect(onEdit).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole('button', { name: 'Close details' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    // The toolbar and shared close control sit in the same detail header.
    const toolbar = screen.getByRole('toolbar', { name: 'Epic actions' });
    expect(screen.getByRole('button', { name: 'Close details' }).parentElement).toBe(
      toolbar.parentElement,
    );
    expect(within(toolbar).getByRole('button', { name: 'Edit epic' })).toBeTruthy();
  });

  it('marks a draft epic in its details', () => {
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('DRAFTY', { draft: 'human', body: 'Plan.' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText('Draft')).toBeTruthy();
  });

  it('says there are no epic details yet when the body is empty', async () => {
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { body: '   ' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onClose={() => {}}
      />,
    );
    expect(await screen.findByText('No epic details yet')).toBeTruthy();
    // The details are the only placeholder: the Markdown view's own "No description." is not shown too.
    expect(screen.queryByText('No description.')).toBeNull();
  });

  it('says in Japanese that there are no epic details yet', async () => {
    selectLocale('ja');
    renderDetail(
      <EpicDetailPanel
        projectId={PROJECT_A.id}
        epic={epic('BUG', { body: '' })}
        onEdit={() => {}}
        onDelete={async () => {}}
        onClose={() => {}}
      />,
    );
    expect(await screen.findByText('エピックの詳細はまだありません')).toBeTruthy();
  });
});
