import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Agent } from '../../shared/api/agents';
import { AgentRegistrationForm } from './AgentRegistrationForm';

afterEach(cleanup);

const providers = [
  {
    id: 'example-agent',
    label: 'Example Agent',
    tool: 'external:example-agent',
    autoApproveArgs: [],
  },
];

const agent = (tool: Agent['tool']): Agent => ({
  id: 'A-2',
  name: 'Builder',
  roles: { planning: false, execution: true },
  tool,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
});

const options = () => screen.getAllByRole('option').map((option) => option.textContent);

it('offers the built-in tools and each registered provider, and saves the one chosen', async () => {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<AgentRegistrationForm providers={providers} onSave={onSave} onClose={() => {}} />);
  expect(options()).toEqual(['No tool', 'Codex', 'Claude Code', 'Example Agent']);
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Builder' } });
  fireEvent.change(screen.getByLabelText('Tool'), {
    target: { value: 'external:example-agent' },
  });
  fireEvent.click(screen.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(onSave).toHaveBeenCalled());
  expect(onSave).toHaveBeenCalledWith({
    name: 'Builder',
    tool: 'external:example-agent',
  });
});

it('lists only the built-in tools when no provider is registered', () => {
  render(<AgentRegistrationForm onSave={vi.fn()} onClose={() => {}} />);
  expect(options()).toEqual(['No tool', 'Codex', 'Claude Code']);
});

it('keeps the tool of an agent whose provider was removed from the file', () => {
  render(
    <AgentRegistrationForm agent={agent('external:gone')} onSave={vi.fn()} onClose={() => {}} />,
  );
  expect(options()).toContain('gone (not registered)');
  expect((screen.getByLabelText('Tool') as HTMLSelectElement).value).toBe('external:gone');
});
