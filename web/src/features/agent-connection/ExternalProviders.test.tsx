import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ExternalProviders } from './ExternalProviders';

afterEach(cleanup);

const provider = (id: string, autoApproveArgs: string[]) => ({
  id,
  label: `${id} label`,
  tool: `external:${id}`,
  autoApproveArgs,
});

it('shows nothing while no provider is registered', () => {
  const { container } = render(<ExternalProviders providers={[]} />);
  expect(container.innerHTML).toBe('');
});

it('lists the providers with no note on terms, and no warning for a plain registration', () => {
  render(<ExternalProviders providers={[provider('one', []), provider('two', [])]} />);
  expect(screen.getByText('one label')).toBeTruthy();
  expect(screen.getByText('two label')).toBeTruthy();
  expect(screen.queryByText(/terms of a provider/)).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
});

it('warns about the arguments that approve every action', () => {
  render(<ExternalProviders providers={[provider('risky', ['--yolo', '--allow-all=true'])]} />);
  const warning = screen.getByRole('alert');
  expect(warning.textContent).toContain('risky label is registered with --yolo, --allow-all=true');
  expect(warning.textContent).toContain('your responsibility');
});
