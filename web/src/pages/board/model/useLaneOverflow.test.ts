import { describe, expect, it } from 'vitest';
import { laneFit } from './useLaneOverflow';

// The board's lanes area: 24px padding on each side and a 16px gap (app.css).
const PADDING = 48;
const GAP = 16;

describe('laneFit', () => {
  it('keeps the width rules of app.css while four 200px lanes fit', () => {
    expect(laneFit(896, PADDING, GAP)).toBe('all');
    expect(laneFit(1920, PADDING, GAP)).toBe('all');
  });

  it('lets the four lanes share a portrait tablet (768px) with no card open', () => {
    expect(laneFit(895, PADDING, GAP)).toBe('squeeze');
    expect(laneFit(768, PADDING, GAP)).toBe('squeeze');
    expect(laneFit(736, PADDING, GAP)).toBe('squeeze');
  });

  it('shows two lanes at a time when a card is open beside them', () => {
    expect(laneFit(735, PADDING, GAP)).toBe('pair');
    expect(laneFit(480, PADDING, GAP)).toBe('pair');
  });
});
