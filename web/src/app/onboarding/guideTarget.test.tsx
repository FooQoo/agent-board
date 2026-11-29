import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { AskAiDialog } from '../../features/messages/ask/AskAiDialog';
import { sampleRequest, sampleTargetCards } from './guideSamples';

describe('the guide offers the sample cards in Ask AI', () => {
  afterEach(() => vi.restoreAllMocks());

  it('has three sample cards per language, numbered like real tasks', () => {
    for (const locale of ['en', 'ja'] as const) {
      const tasks = sampleTargetCards(locale);
      expect(tasks.map((task) => task.id)).toEqual([1, 2, 3]);
      expect(tasks.every((task) => task.title !== '')).toBe(true);
    }
    expect(sampleTargetCards('ja')[0]?.title).not.toBe(sampleTargetCards('en')[0]?.title);
  });

  it('picks a sample card as the target without any network call', async () => {
    const user = userEvent.setup();
    const fetchSpy = vi.spyOn(globalThis, 'fetch');
    render(
      <AskAiDialog
        initialText={sampleRequest('en')}
        tasks={sampleTargetCards('en')}
        onClose={vi.fn()}
        onSubmit={vi.fn()}
      />,
    );
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /Write the summary/ }));
    await waitFor(() => expect(screen.getByRole('button', { name: '#2' })).toBeTruthy());
    expect(screen.getByText(/Saved on the card/)).toBeTruthy();
    expect(fetchSpy).not.toHaveBeenCalled();
  });
});
