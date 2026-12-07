import { act, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import '../../shared/i18n';
import type { Orchestrator } from './orchestratorApi';
import { OrchestratorList } from './OrchestratorList';

const loadOrchestrators = vi.hoisted(() => vi.fn());
vi.mock('./orchestratorApi', async (original) => ({
  ...(await original<typeof import('./orchestratorApi')>()),
  loadOrchestrators,
}));

const chat: Orchestrator = {
  id: 'O-1',
  tool: 'claude-code',
  workingFolder: 'repo',
  sessionLabel: 'chat',
  approvedVia: 'local',
  approvedAt: null,
  lastActivityAt: '2026-12-01T00:00:00Z',
};

describe('OrchestratorList', () => {
  it('shows the latest read when an older one answers last', async () => {
    let answerOld: (list: Orchestrator[]) => void = () => {};
    loadOrchestrators
      .mockImplementationOnce(() => new Promise((resolve) => (answerOld = resolve)))
      .mockImplementationOnce(async () => []);
    const view = render(<OrchestratorList projectId={'a'.repeat(32)} />);
    // Another project is shown before the first project's read answers.
    view.rerender(<OrchestratorList projectId={'b'.repeat(32)} />);
    expect(await screen.findByText('Not connected')).toBeTruthy();

    await act(async () => answerOld([chat]));
    expect(screen.getByText('Not connected')).toBeTruthy();
    expect(screen.queryByRole('button')).toBeNull();
  });
});
