import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';
import { makeProject, makeTask } from '../../.storybook/support/fixtures';
import { modalDocsParameters } from '../../.storybook/support/modal-docs';
import { DetailData } from '../../.storybook/support/detailData';
import type { AppControllerModel } from './contracts';
import { AppDialogs } from './AppDialogs';

const project = makeProject();
const taskTitle = 'Prepare the release';
const task = makeTask({ id: 31, title: taskTitle });
const meta = {
  title: 'App/App Dialogs',
  component: AppDialogs,
  decorators: [
    // The edit dialog reads the project's versions, so the story serves the task's data.
    (Story) => (
      <DetailData tasks={[task]} epics={[]}>
        <Story />
      </DetailData>
    ),
  ],
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: {
    model: {
      session: {
        dialog: { kind: 'edit', task },
        operation: { id: 1, kind: 'edit', projectId: project.id, saving: false },
      },
      operations: { end: fn(), saveStarted: fn(), saveFailed: fn() },
      tasks: [task],
      boardData: { epics: [] },
      board: { fetchFailed: false },
      projects: { projects: [project] },
      docsProjectId: null,
      setDocsProjectId: fn(),
      subscribeDocs: () => () => {},
    } as unknown as AppControllerModel,
    onSubmit: fn(async () => {}),
    onCloseOperation: fn(),
    onSavingChange: fn(),
    onOpenTask: fn(),
  },
} satisfies Meta<typeof AppDialogs>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Edit: Story = {
  play: async () => {
    await expect(within(document.body).findByRole('dialog')).resolves.toBeInTheDocument();
  },
};
