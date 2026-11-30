import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { Textarea } from './textarea';

afterEach(cleanup);

describe('Textarea', () => {
  it('keeps the phone keyboard from offering contacts and addresses', () => {
    render(<Textarea aria-label="Note" />);
    const field = screen.getByRole('textbox', { name: 'Note' });
    expect(field.getAttribute('autocomplete')).toBe('off');
    expect(field.getAttribute('data-form-type')).toBe('other');
  });

  it('lets a caller choose another autocomplete value', () => {
    render(<Textarea aria-label="Note" autoComplete="on" />);
    expect(screen.getByRole('textbox', { name: 'Note' }).getAttribute('autocomplete')).toBe('on');
  });
});
