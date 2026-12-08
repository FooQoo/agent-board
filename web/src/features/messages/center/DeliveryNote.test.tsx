import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import '@/shared/i18n';
import { DeliveryNote } from './MessageDetailParts';

describe('DeliveryNote', () => {
  it('says a note was delivered, or acknowledged', () => {
    const { rerender } = render(<DeliveryNote delivery="delivered" />);
    expect(screen.getByText('Delivered to the card’s session.')).toBeTruthy();
    rerender(<DeliveryNote delivery="acknowledged" />);
    expect(screen.getByText('The card’s session acknowledged it.')).toBeTruthy();
  });

  it('says a stored note is not handed over yet, and nothing for a request with no card', () => {
    const { container, rerender } = render(<DeliveryNote delivery="pending" />);
    expect(container.textContent).toContain('Not handed to the card’s agent yet.');
    rerender(<DeliveryNote delivery={null} />);
    expect(container.textContent).toBe('');
  });
});
