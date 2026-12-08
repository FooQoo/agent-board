import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Agent } from '../../shared/model/agents';
import { HttpError } from '../../shared/api/errors';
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
  archivedAt: null,
  connection: null,
});

/** The radio options of a group, by its name: the labels in the order they are drawn. */
const options = (group = 'Tool') =>
  within(screen.getByRole('radiogroup', { name: group }))
    .getAllByRole('radio')
    .map((radio) => radio.closest('label')?.textContent);
const choose = (name: string) => fireEvent.click(screen.getByRole('radio', { name }));

it('offers the built-in tools and each registered provider, and saves the one chosen', async () => {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<AgentRegistrationForm providers={providers} onSave={onSave} onClose={() => {}} />);
  expect(options()).toEqual(['No tool', 'Codex', 'Claude Code', 'Example Agent']);
  fireEvent.change(screen.getByLabelText('Name'), { target: { value: 'Builder' } });
  choose('Example Agent');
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
  expect(screen.getByRole('radio', { name: 'Execution' }).getAttribute('aria-checked')).toBe(
    'true',
  );
  choose('Planning and execution');
  fireEvent.click(screen.getByRole('button', { name: 'Save' }));
  await waitFor(() => expect(onSave).toHaveBeenCalled());
  expect(onSave).toHaveBeenCalledWith({
    name: 'Builder',
    roles: { planning: true, execution: true },
    tool: 'codex',
    maxSessions: 3,
  });
});

it('shows the reason the server gives for refusing a change', async () => {
  const onSave = vi
    .fn()
    .mockRejectedValue(
      new HttpError('Another agent is already named Builder.', 409, 'agent_name_taken'),
    );
  const onClose = vi.fn();
  render(<AgentRegistrationForm agent={agent('codex')} onSave={onSave} onClose={onClose} />);
  choose('None');
  fireEvent.click(screen.getByRole('button', { name: 'Save' }));
  expect((await screen.findByRole('alert')).textContent).toBe(
    'Another agent is already named Builder.',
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
  expect(
    screen.getByRole('radio', { name: 'gone (not registered)' }).getAttribute('aria-checked'),
  ).toBe('true');
});

it('edits the session limit and rejects zero or a fraction', async () => {
  const onSave = vi.fn().mockResolvedValue(undefined);
  render(<AgentRegistrationForm agent={agent('codex')} onSave={onSave} onClose={() => {}} />);
  const limit = screen.getByRole('spinbutton', { name: 'Concurrent sessions' }) as HTMLInputElement;
  const save = screen.getByRole('button', { name: 'Save' }) as HTMLButtonElement;
  expect(limit.value).toBe('3');
  // The field says that the one number applies to plans and to runs separately.
  const hint = document.getElementById(limit.getAttribute('aria-describedby') ?? '');
  expect(hint?.textContent).toContain('Applies to plans and to runs separately.');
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
