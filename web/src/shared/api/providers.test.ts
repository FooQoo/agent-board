import { afterEach, expect, it, vi } from 'vitest';
import {
  forgetProviderLabels,
  isExternalTool,
  loadProviderLabels,
  loadProviders,
} from './providers';

afterEach(() => {
  vi.unstubAllGlobals();
  forgetProviderLabels();
});

const provider = {
  id: 'example-agent',
  label: 'Example Agent',
  tool: 'external:example-agent',
  autoApproveArgs: [],
};

it('reads the registered providers', async () => {
  const fetcher = vi.fn().mockResolvedValue(Response.json({ providers: [provider] }));
  vi.stubGlobal('fetch', fetcher);
  await expect(loadProviders()).resolves.toEqual([provider]);
  expect(fetcher.mock.calls[0]?.[0]).toBe('/api/providers');
});

it('keeps the labels by tool for the page, and tries again after a failed read', async () => {
  const fetcher = vi
    .fn()
    .mockResolvedValueOnce(Response.json({}, { status: 500 }))
    .mockResolvedValue(Response.json({ providers: [provider] }));
  vi.stubGlobal('fetch', fetcher);
  expect((await loadProviderLabels()).size).toBe(0);
  const labels = await loadProviderLabels();
  expect(labels.get('external:example-agent')).toBe('Example Agent');
  await loadProviderLabels();
  expect(fetcher).toHaveBeenCalledTimes(2);
});

it('tells an external tool from a built-in one', () => {
  expect(isExternalTool('external:example-agent')).toBe(true);
  expect(isExternalTool('codex')).toBe(false);
});
