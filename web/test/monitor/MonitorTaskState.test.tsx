import { render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { selectLocale } from '../../src/shared/i18n';
import { MonitorTask } from '../../src/pages/monitor/components/MonitorTask';
import type { MonitorTask as MonitorTaskModel } from '../../src/pages/monitor/contracts';
import { PROJECT_A, makeTask } from '../fixtures';

beforeEach(() => selectLocale('en'));

const lanes = ['backlog', 'todo', 'doing', 'done'] as const;
const owners = ['ai', 'human'] as const;

function renderCard(task: MonitorTaskModel['task']) {
  const section = task.taskStatus as (typeof lanes)[number];
  return render(
    <MonitorTask
      item={{ projectId: PROJECT_A.id, projectName: PROJECT_A.name, task }}
      section={section}
    />,
  );
}

describe('phone card state label', () => {
  for (const taskStatus of lanes) {
    for (const assignee of owners) {
      it(`shows no state label for a ${assignee} card in ${taskStatus}: the section names the lane`, () => {
        const { container } = renderCard(makeTask({ id: 7, taskStatus, assignee }));
        expect(container.querySelector('.status-label')).toBeNull();
      });
    }
  }

  it('shows who owns the card, as on the PC board', () => {
    renderCard(makeTask({ id: 8, taskStatus: 'doing', assignee: 'human' }));
    expect(screen.getByRole('img', { name: 'User' })).toBeTruthy();
  });
});
