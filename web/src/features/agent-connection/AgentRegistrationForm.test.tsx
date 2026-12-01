import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Agent } from '../../shared/api/agents';
import { WriteError } from '../../shared/api/writeErrors';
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
  maxSessions: 3,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
});

const options = (label = 'Tool') =>
  Array.from((screen.getByLabelText(label) as HTMLSelectElement).options).map(
    (option) => option.textContent,
  );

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
    roles: { planning: false, execution: false },
    tool: 'external:example-agent',
  });
});

it('offers the four roles and saves the pair of roles the choice stands for', async () => {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<AgentRegistrationForm agent={agent('codex')} onSave={onSave} onClose={() => {}} />);
  expect(options('Role')).toEqual(['None', 'Planning', 'Execution', 'Planning and execution']);
  expect((screen.getByLabelText('Role') as HTMLSelectElement).value).toBe('execution');
  fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'both' } });
  fireEvent.click(screen.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(onSave).toHaveBeenCalled());
  expect(onSave).toHaveBeenCalledWith({
    name: 'Builder',
    roles: { planning: true, execution: true },
    tool: 'codex',
    maxSessions: 3,
  });
});

it('shows the reason the server gives for refusing a role change', async () => {
  const onSave = vi
    .fn()
    .mockRejectedValue(
      new WriteError('The execution default cannot lose the execution role.', 422, 'invalid_value'),
    );
  const onClose = vi.fn();
  render(<AgentRegistrationForm agent={agent('codex')} onSave={onSave} onClose={onClose} />);
  fireEvent.change(screen.getByLabelText('Role'), { target: { value: 'none' } });
  fireEvent.click(screen.getByRole('button', { name: 'Save' }));
  expect((await screen.findByRole('alert')).textContent).toBe(
    'The execution default cannot lose the execution role.',
  );
  expect(onClose).not.toHaveBeenCalled();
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

it('edits the session limit and rejects zero or a fraction', async () => {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<AgentRegistrationForm agent={agent('codex')} onSave={onSave} onClose={() => {}} />);
  const limit = screen.getByRole('spinbutton', { name: 'Concurrent sessions' }) as HTMLInputElement;
  const save = screen.getByRole('button', { name: 'Save' }) as HTMLButtonElement;
  expect(limit.value).toBe('3');
  for (const value of ['0', '2.5']) {
    fireEvent.change(limit, { target: { value } });
    expect(save.disabled).toBe(true);
  }
  fireEvent.change(limit, { target: { value: '2' } });
  fireEvent.click(save);
  await waitFor(() =>
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ maxSessions: 2 })),
  );
});
