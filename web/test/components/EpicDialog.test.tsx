import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { renderProgressTask } from '../support/composition';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HttpError } from '../../src/app/api';
import { EpicDialog, type EpicApi } from '../../src/features/epics/editor/EpicDialog';
import { selectLocale } from '../../src/shared/i18n';
import type { Task, Epic } from '../../src/shared/model/types';
import { makeTask } from '../fixtures';
import type { ChangeSubscription } from '../../src/shared/ui/editor/useFollowLatest';

vi.mock(
  '../../src/shared/rich-editor/RichMarkdownEditor',
  () => import('../editor/fakeRichEditor'),
);

const DOCUMENT = '## Goal\n\nShare the plan.\n\n## Steps\n\nDo it.';
const IMAGE = 'c'.repeat(32);

const EPIC: Epic = {
  id: 'FILE-SHARE',
  name: 'File share',
  color: '#7C3AED',
  draft: null,
  document: DOCUMENT,
  body: DOCUMENT,
  waves: [],
  wavesError: false,
  attachments: [
    {
      id: IMAGE,
      name: 'shot.png',
      mediaType: 'image/png',
      size: 10,
      createdAt: '2026-10-02T00:00:00Z',
    },
  ],
  createdAt: '2026-10-02T00:00:00Z',
  updatedAt: '2026-10-02T00:00:00Z',
};

const ref = { id: 'FILE-SHARE', name: 'File share', color: '#7C3AED' };

function tasks(): Task[] {
  return [
    makeTask({ id: 24, title: 'Save shared doc', taskStatus: 'done', epic: ref }),
    makeTask({ id: 25, title: 'Image preview', taskStatus: 'doing', assignee: 'ai', epic: ref }),
    makeTask({ id: 27, title: 'Sync to board', taskStatus: 'todo' }),
    makeTask({
      id: 28,
      title: 'CLI command',
      taskStatus: 'todo',
      epic: { id: 'OTHER', name: 'Other', color: '#111111' },
    }),
    makeTask({ id: 29, title: 'Plain task', taskStatus: 'todo' }),
  ];
}

function fakeApi(overrides: Partial<EpicApi> = {}) {
  const calls: string[] = [];
  const api: EpicApi = {
    addImages: vi.fn(async () => {
      calls.push('addImages');
    }),
    removeImage: vi.fn(async (id: string) => {
      calls.push(`removeImage:${id.slice(0, 4)}`);
    }),
    save: vi.fn(async () => {
      calls.push('save');
    }),
    enterDraft: vi.fn(async () => {
      calls.push('enterDraft');
      return { ...EPIC, draft: 'human' as const };
    }),
    leaveDraft: vi.fn(async () => {
      calls.push('leaveDraft');
    }),
    saveWaves: vi.fn(async (waves: number[][]) => {
      calls.push(`saveWaves:${waves.map((wave) => wave.join(',')).join(';')}`);
    }),
    remove: vi.fn(async () => {
      calls.push('remove');
    }),
    ...overrides,
  };
  return { api, calls };
}

async function openEpic(
  api: EpicApi,
  options: {
    onOpenTask?: (id: number) => void;
    epic?: Epic;
    board?: Task[];
    subscribe?: ChangeSubscription;
    load?: () => Promise<Epic | null>;
  } = {},
) {
  const onClosed = vi.fn();
  function Host() {
    const [open, setOpen] = useState(false);
    return (
      <>
        <button type="button" onClick={() => setOpen(true)}>
          Open epic
        </button>
        {open && (
          <EpicDialog
            epic={options.epic ?? EPIC}
            tasks={options.board ?? tasks()}
            api={api}
            subscribe={options.subscribe}
            load={options.load}
            renderTask={renderProgressTask}
            onOpenTask={options.onOpenTask ?? vi.fn()}
            onClose={() => {
              setOpen(false);
              onClosed();
            }}
          />
        )}
      </>
    );
  }
  render(<Host />);
  const opener = screen.getByRole('button', { name: 'Open epic' });
  await userEvent.click(opener);
  return {
    opener,
    onClosed,
    dialog: screen.getByRole('dialog', { name: /Epic preview|エピックのプレビュー/ }),
  };
}

const button = (root: HTMLElement, name: string) =>
  within(root).getByRole('button', { name }) as HTMLButtonElement;

const bodyOf = (root: HTMLElement) =>
  within(root).getByRole('textbox', { name: 'Epic details (Markdown)' }) as HTMLTextAreaElement;

function setDocument(text: string, root: HTMLElement) {
  fireEvent.change(bodyOf(root), { target: { value: text } });
}

function setName(text: string, root: HTMLElement) {
  fireEvent.change(within(root).getByLabelText('Title'), { target: { value: text } });
}

function setColor(text: string, root: HTMLElement) {
  const trigger = within(root).getByRole('button', { name: 'Choose a label color' });
  fireEvent.click(trigger);
  fireEvent.change(screen.getByLabelText('HEX'), { target: { value: text } });
  fireEvent.click(trigger);
}

/** The checkbox of the task with this ID in the task list. */
function rowName(root: HTMLElement, id: number): HTMLButtonElement {
  const row = root.querySelector<HTMLElement>(`[data-task-id="${id}"]`);
  if (!row) throw new Error(`no row for #${id}`);
  return within(row).getByRole('button') as HTMLButtonElement;
}

/** The images panel folds by default; a test opens it before it reads or removes an image. */
async function openImages(root: HTMLElement) {
  await userEvent.click(within(root).getByRole('button', { name: /^Attachments/ }));
}

function rowIds(root: HTMLElement): string[] {
  const list = within(root).getByRole('list', { name: 'Progress' });
  return [...list.querySelectorAll('[data-task-id]')].map(
    (item) => item.getAttribute('data-task-id') ?? '',
  );
}

beforeEach(() => selectLocale('en'));
afterEach(() => {
  cleanup();
  selectLocale('en');
});

describe('epic dialog layout', () => {
  it('puts the label row in the right column above the images panel, and the name first in the centre', async () => {
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    const row = dialog.querySelector('.epic-label-row') as HTMLElement;
    const aside = row.parentElement as HTMLElement;
    expect(aside.classList.contains('editor__aside')).toBe(true);
    await openImages(aside);
    const panel = within(aside).getByRole('region', { name: 'Image attachments' });
    expect(row.compareDocumentPosition(panel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(row).queryByLabelText('HEX')).toBeNull();
    expect(within(row).queryByRole('textbox')).toBeNull();
    expect(within(row).getByLabelText('Choose a label color')).toBeTruthy();
    const main = dialog.querySelector('.editor__main') as HTMLElement;
    expect(main.contains(row)).toBe(false);
    expect(within(main.firstElementChild as HTMLElement).getByLabelText('Title')).toBeTruthy();
  });

  it('previews the color from the palette HEX field on the label', async () => {
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    const row = dialog.querySelector('.epic-label-row') as HTMLElement;
    expect(within(dialog).queryByLabelText('HEX')).toBeNull();
    setColor('#00ff00', dialog);
    const chip = row.querySelector('.editor__epic-chip') as HTMLElement;
    expect(chip.style.background).toBe('rgb(0, 255, 0)');
    expect(within(dialog).queryByText('Use #RRGGBB.')).toBeNull();
    expect(row.querySelector('.epic-label-row__error')).toBeNull();
  });

  it('shows the epic ID, the title, the outline, the task list, the name, color, epic details and images', async () => {
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    expect(within(dialog).getAllByText('FILE-SHARE').length).toBeGreaterThan(0);
    expect(within(dialog).getByText('Epic preview')).toBeTruthy();
    expect(within(dialog).queryByText('Draft', { selector: '.editor__badge' })).toBeNull();
    expect((within(dialog).getByLabelText('Title') as HTMLInputElement).value).toBe('File share');
    expect(
      (within(dialog).getByLabelText('Choose a label color') as HTMLButtonElement).style.background,
    ).toBe('rgb(124, 58, 237)');
    expect(
      within(within(dialog).getByRole('navigation', { name: 'Outline' }))
        .getAllByRole('button')
        .map((item) => item.textContent),
    ).toEqual(['01Goal', '02Steps']);
    expect(rowIds(dialog)).toEqual(['24', '25']);
    await openImages(dialog);
    expect(within(dialog).getByRole('region', { name: 'Image attachments' })).toBeTruthy();
    expect(within(dialog).getByText('shot.png')).toBeTruthy();
    expect(within(dialog).getByText('No changes')).toBeTruthy();
    expect(button(dialog, 'Save').disabled).toBe(true);
  });

  it('preserves a draft epic when saving its name', async () => {
    const { api } = fakeApi();
    const { dialog, onClosed } = await openEpic(api, {
      epic: { ...EPIC, draft: 'human' as const },
    });
    setName('Renamed draft', dialog);
    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(api.save).toHaveBeenCalledWith({
      name: 'Renamed draft',
      color: EPIC.color.toUpperCase(),
      body: DOCUMENT,
    });
    expect(api.enterDraft).not.toHaveBeenCalled();
    expect(api.leaveDraft).not.toHaveBeenCalled();
  });
});

describe('progress table', () => {
  it('lists the tasks of the epic in the saved order, the unlisted ones after them by ID', async () => {
    const { api } = fakeApi();
    const epic = { ...EPIC, waves: [[25], [24]] };
    await openEpic(api, { epic });
    const dialog = await screen.findByRole('dialog');
    expect(rowIds(dialog)).toEqual(['25', '24']);
    const first = within(dialog).getByRole('listitem', { name: 'Wave 1' });
    expect(first.querySelector('.epic-wave__status')?.textContent).toBe('In progress');
    const second = within(dialog).getByRole('listitem', { name: 'Wave 2' });
    expect(second.querySelector('.epic-wave__status')?.textContent).toBe('Done');
  });

  it('shows the tasks of a wave side by side with their count, and the unlisted ones last', async () => {
    const { api } = fakeApi();
    const epic = { ...EPIC, waves: [[25, 24]] };
    const board = [...tasks(), makeTask({ id: 30, title: 'Loose task', epic: ref })];
    await openEpic(api, { epic, board });
    const dialog = await screen.findByRole('dialog');
    expect(rowIds(dialog)).toEqual(['25', '24', '30']);
    const wave = within(dialog).getByRole('listitem', { name: 'Wave 1' });
    expect(within(wave).getByText('2 in parallel')).toBeTruthy();
    expect(within(dialog).getByRole('listitem', { name: 'Not in a wave' })).toBeTruthy();
    expect(within(dialog).getByText('Drop here for a new wave')).toBeTruthy();
  });

  it('shows no membership checks and no task filter', async () => {
    const { api } = fakeApi();
    await openEpic(api);
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).queryByRole('button', { name: 'Filter tasks' })).toBeNull();
    expect(within(dialog).queryByRole('checkbox', { name: /Include in this epic/ })).toBeNull();
  });
});

describe('saving', () => {
  it('saves reference conditions as plain Markdown without a separate conditions editor', async () => {
    const { api } = fakeApi();
    const { dialog, onClosed } = await openEpic(api);
    expect(within(dialog).queryByRole('button', { name: /^Acceptance conditions/ })).toBeNull();
    const text = `${DOCUMENT}\n\n## Completion conditions\n\n- [ ] The plan is saved.`;
    setDocument(text, dialog);
    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(api.save).toHaveBeenCalledWith({
      name: 'File share',
      color: '#7C3AED',
      body: text,
      draft: null,
    });
  });

  it('saves images, then the order, then the epic in one last request', async () => {
    const { api, calls } = fakeApi();
    const { dialog, onClosed } = await openEpic(api);
    await openImages(dialog);
    const file = new File(['x'], 'new.png', { type: 'image/png' });
    const input = within(dialog)
      .getByRole('region', { name: 'Image attachments' })
      .querySelector('input[type="file"]') as HTMLInputElement;
    await userEvent.upload(input, file);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Remove shot.png' }));
    setDocument('## Goal\n\nChanged.', dialog);
    setName('Renamed epic', dialog);
    setColor('#00ff00', dialog);
    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(calls).toEqual(['enterDraft', `removeImage:${IMAGE.slice(0, 4)}`, 'addImages', 'save']);
    expect(api.save).toHaveBeenCalledWith({
      name: 'Renamed epic',
      color: '#00FF00',
      body: '## Goal\n\nChanged.',
      draft: null,
    });
  });

  it('does not send anything and keeps Save disabled when nothing changed', async () => {
    const { api, calls } = fakeApi();
    const { dialog } = await openEpic(api);
    expect(button(dialog, 'Save').disabled).toBe(true);
    expect(calls).toEqual([]);
  });

  it('keeps Save disabled for an empty name', async () => {
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    setName('', dialog);
    expect(button(dialog, 'Save').disabled).toBe(true);
  });

  it('blocks every edit and every close while saving', async () => {
    let finish!: () => void;
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const { api } = fakeApi({ save: vi.fn(() => pending) });
    const { dialog, onClosed } = await openEpic(api);
    setDocument('slow', dialog);
    await userEvent.click(button(dialog, 'Save'));
    const saving = button(dialog, 'Save');
    expect(saving.disabled).toBe(true);
    expect(saving.type).toBe('submit');
    expect(saving.getAttribute('aria-busy')).toBe('true');
    expect(saving.querySelector('.spinner-ui__icon')).not.toBeNull();
    expect(button(dialog, 'Cancel').disabled).toBe(true);
    expect((within(dialog).getByLabelText('Title') as HTMLInputElement).disabled).toBe(true);
    expect(bodyOf(dialog).disabled).toBe(true);
    expect(rowName(dialog, 24).disabled).toBe(true);
    await userEvent.keyboard('{Escape}');
    expect(onClosed).not.toHaveBeenCalled();
    await act(async () => finish());
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
  });
});

describe('save failures', () => {
  it('shows the step that failed, keeps the input, and retries only what is left', async () => {
    const { api, calls } = fakeApi();
    let failFirst = true;
    api.save = vi.fn(async () => {
      calls.push('save');
      if (failFirst) {
        failFirst = false;
        throw new HttpError('Epic is busy.', 409, 'epic_busy');
      }
    });
    const { dialog, onClosed } = await openEpic(api);
    setDocument('kept plan', dialog);
    setName('Renamed epic', dialog);
    await userEvent.click(button(dialog, 'Save'));

    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('Could not save the epic details.');
    expect(alert.textContent).toContain('Your input is kept');
    expect(onClosed).not.toHaveBeenCalled();
    expect(bodyOf(dialog).value).toBe('kept plan');
    expect((within(dialog).getByLabelText('Title') as HTMLInputElement).value).toBe('Renamed epic');

    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(calls).toEqual(['enterDraft', 'save', 'save']);
  });

  it('stops at the image step and does not save the epic details', async () => {
    const { api, calls } = fakeApi({
      removeImage: vi.fn(async () => {
        throw new TypeError('Failed to fetch');
      }),
    });
    const { dialog } = await openEpic(api);
    setDocument('kept', dialog);
    await openImages(dialog);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Remove shot.png' }));
    await userEvent.click(button(dialog, 'Save'));
    expect((await within(dialog).findByRole('alert')).textContent).toContain('the images');
    expect(calls).toEqual(['enterDraft']);
    expect(bodyOf(dialog).value).toBe('kept');
  });
});

describe('epic details document', () => {
  it('labels the details editor in Japanese when the locale is Japanese', async () => {
    selectLocale('ja');
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    expect(within(dialog).getByRole('textbox', { name: 'エピックの詳細 (Markdown)' })).toBeTruthy();
  });

  it('saves the whole document as document when the stored order cannot be read', async () => {
    const broken = '---\nwaves: [\n---\n## Goal\n\nKeep.';
    const changed = '---\nwaves: [\n---\n## Goal\n\nChanged.';
    const stored = { ...EPIC, document: broken, body: broken, wavesError: true };
    const { api } = fakeApi({
      enterDraft: vi.fn(async () => ({ ...stored, draft: 'human' as const })),
    });
    const { dialog, onClosed } = await openEpic(api, { epic: stored });
    setDocument(changed, dialog);
    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(api.save).toHaveBeenCalledWith({
      name: 'File share',
      color: '#7C3AED',
      document: changed,
      draft: null,
    });
  });

  it('names the epic details in the failure message when they cannot be saved', async () => {
    const { api } = fakeApi({
      save: vi.fn(async () => {
        throw new TypeError('Failed to fetch');
      }),
    });
    const { dialog } = await openEpic(api);
    setDocument('## Goal\n\nChanged.', dialog);
    await userEvent.click(button(dialog, 'Save'));
    expect((await within(dialog).findByRole('alert')).textContent).toContain('the epic details');
  });
});

describe('deleting the epic', () => {
  it('has no delete button; the epic is deleted from its details panel', async () => {
    const { api, calls } = fakeApi();
    const { dialog } = await openEpic(api);
    expect(within(dialog).queryByRole('button', { name: 'Delete epic' })).toBeNull();
    expect(calls).toEqual([]);
  });
});

describe('task names and unsaved changes', () => {
  it('opens the task directly when nothing changed', async () => {
    const { api } = fakeApi();
    const onOpenTask = vi.fn();
    const { dialog } = await openEpic(api, { onOpenTask });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save shared doc' }));
    expect(onOpenTask).toHaveBeenCalledWith(24);
  });

  it('asks first when there are changes, Back keeps the edit, and Discard and move opens the task', async () => {
    const { api } = fakeApi();
    const onOpenTask = vi.fn();
    const { dialog } = await openEpic(api, { onOpenTask });
    setDocument('edited', dialog);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save shared doc' }));
    const confirm = await screen.findByRole('dialog', { name: 'Discard changes?' });
    expect(screen.getAllByRole('dialog', { hidden: true })).toHaveLength(1);
    expect(onOpenTask).not.toHaveBeenCalled();
    await userEvent.click(within(confirm).getByRole('button', { name: 'Back' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: 'Discard changes?' })).toBeNull(),
    );
    const reopened = await screen.findByRole('dialog');
    expect(bodyOf(reopened).value).toBe('edited');

    await userEvent.click(within(reopened).getByRole('button', { name: 'Save shared doc' }));
    const again = await screen.findByRole('dialog', { name: 'Discard changes?' });
    await userEvent.click(within(again).getByRole('button', { name: 'Discard and move' }));
    expect(onOpenTask).toHaveBeenCalledWith(24);
  });

  it('asks before closing with changes and returns the focus to the label on close', async () => {
    const { api } = fakeApi();
    const { dialog, onClosed, opener } = await openEpic(api);
    setName('Other name', dialog);
    await userEvent.click(button(dialog, 'Cancel'));
    const confirm = await screen.findByRole('dialog', { name: 'Discard changes?' });
    expect(onClosed).not.toHaveBeenCalled();
    await userEvent.click(within(confirm).getByRole('button', { name: 'Discard and close' }));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(document.activeElement).toBe(opener));
  });
});

describe('the draft lock', () => {
  it('does not enter a draft or write anything while the dialog is only read', async () => {
    const { api, calls } = fakeApi();
    const { dialog } = await openEpic(api);
    expect(calls).toEqual([]);
    expect(within(dialog).queryByText('Draft')).toBeNull();
    expect(button(dialog, 'Save').disabled).toBe(true);
  });

  it('enters a draft once at the first difference and shows the chip and the lock line', async () => {
    const { api } = fakeApi();
    const { dialog } = await openEpic(api);
    setName('Renamed', dialog);
    await waitFor(() => expect(button(dialog, 'Save').disabled).toBe(false));
    setName('Renamed again', dialog);
    expect(api.enterDraft).toHaveBeenCalledTimes(1);
    expect(within(dialog).getByText('Draft')).toBeTruthy();
    expect(
      within(dialog).getByText(
        "You have unsaved changes. Agents can't change this epic until you save.",
      ),
    ).toBeTruthy();
  });

  it('keeps Save disabled and says so when the epic changed before the draft was entered', async () => {
    const { api } = fakeApi({
      enterDraft: vi.fn(async () => ({
        ...EPIC,
        draft: 'human' as const,
        name: 'Changed by an agent',
      })),
    });
    const { dialog } = await openEpic(api);
    setName('Mine', dialog);
    expect(
      await within(dialog).findByText("This epic changed while it was open, so it can't be saved."),
    ).toBeTruthy();
    expect(within(dialog).getByText('You have unsaved changes.')).toBeTruthy();
    expect(button(dialog, 'Save').disabled).toBe(true);
    expect((within(dialog).getByLabelText('Title') as HTMLInputElement).value).toBe('Mine');
  });

  it('shows the error band when the draft cannot be entered, and retries it', async () => {
    const enterDraft = vi
      .fn<EpicApi['enterDraft']>()
      .mockRejectedValueOnce(new TypeError('Failed to fetch'))
      .mockResolvedValue({ ...EPIC, draft: 'human' as const });
    const { api } = fakeApi({ enterDraft });
    const { dialog } = await openEpic(api);
    setName('Mine', dialog);
    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('Could not save');
    expect(button(dialog, 'Save').disabled).toBe(true);
    await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));
    await waitFor(() => expect(button(dialog, 'Save').disabled).toBe(false));
    expect(enterDraft).toHaveBeenCalledTimes(2);
  });

  it('takes the draft back when the changes are discarded', async () => {
    const { api, calls } = fakeApi();
    const { dialog, onClosed } = await openEpic(api);
    setName('Other', dialog);
    await waitFor(() => expect(button(dialog, 'Save').disabled).toBe(false));
    await userEvent.click(button(dialog, 'Cancel'));
    const confirm = await screen.findByRole('dialog', { name: 'Discard changes?' });
    await userEvent.click(within(confirm).getByRole('button', { name: 'Discard and close' }));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(calls).toEqual(['enterDraft', 'leaveDraft']);
  });

  it('does not take the draft back after a successful save', async () => {
    const { api, calls } = fakeApi();
    const { dialog, onClosed } = await openEpic(api);
    setName('Other', dialog);
    await waitFor(() => expect(button(dialog, 'Save').disabled).toBe(false));
    await userEvent.click(button(dialog, 'Save'));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(calls).toEqual(['enterDraft', 'save']);
  });

  it('leaves an epic that was a draft before the dialog opened as a draft when discarding', async () => {
    const { api, calls } = fakeApi();
    const { dialog, onClosed } = await openEpic(api, {
      epic: { ...EPIC, draft: 'human' as const },
    });
    expect(within(dialog).getByText('Draft')).toBeTruthy();
    setName('Other', dialog);
    await userEvent.click(button(dialog, 'Cancel'));
    const confirm = await screen.findByRole('dialog', { name: 'Discard changes?' });
    await userEvent.click(within(confirm).getByRole('button', { name: 'Discard and close' }));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));
    expect(calls).toEqual([]);
  });
});

describe('following the latest', () => {
  function notifier() {
    let notify: () => void = () => {};
    const subscribe: ChangeSubscription = (listener) => {
      notify = listener;
      return () => {};
    };
    return { subscribe, fire: () => notify() };
  }

  it('shows the latest content and the update time while nothing is changed, and stops at the first difference', async () => {
    const { subscribe, fire } = notifier();
    const load = vi.fn(async () => ({ ...EPIC, name: 'Renamed by an agent' }));
    const { api } = fakeApi();
    const { dialog } = await openEpic(api, { subscribe, load });
    await act(async () => fire());
    await waitFor(() =>
      expect((within(dialog).getByLabelText('Title') as HTMLInputElement).value).toBe(
        'Renamed by an agent',
      ),
    );
    expect(within(dialog).getByText(/^Updated at /)).toBeTruthy();
    expect(button(dialog, 'Save').disabled).toBe(true);

    setName('Mine', dialog);
    await act(async () => fire());
    expect(load).toHaveBeenCalledTimes(1);
    expect((within(dialog).getByLabelText('Title') as HTMLInputElement).value).toBe('Mine');
  });

  it('does not change the screen when the latest holds the same content', async () => {
    const { subscribe, fire } = notifier();
    const load = vi.fn(async () => ({ ...EPIC, updatedAt: '2026-10-03T00:00:00Z' }));
    const { api } = fakeApi();
    const { dialog } = await openEpic(api, { subscribe, load });
    await act(async () => fire());
    expect(load).toHaveBeenCalled();
    expect(within(dialog).queryByText(/^Updated at /)).toBeNull();
    expect(within(dialog).getByText('No changes')).toBeTruthy();
  });
});
