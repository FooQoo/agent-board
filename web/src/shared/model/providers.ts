import { getJson } from '../api/http';

/** The prefix of the tool of an agent that runs with a provider the user registered. */
export const EXTERNAL_TOOL_PREFIX = 'external:';

/** One external provider the user registered in the provider registry. */
export interface ExternalProvider {
  id: string;
  label: string;
  /** What an agent stores as its tool: `external:<id>`. */
  tool: string;
  /** Arguments of the registration that approve every action without asking; usually none. */
  autoApproveArgs: string[];
}

export const isExternalTool = (tool: string): boolean => tool.startsWith(EXTERNAL_TOOL_PREFIX);

export async function loadProviders(): Promise<ExternalProvider[]> {
  const { providers } = await getJson<{ providers: ExternalProvider[] }>('/api/providers');
  return providers;
}

let labels: Promise<Map<string, string>> | null = null;

/** The labels of the registered providers by tool, read once for the page. */
export function loadProviderLabels(): Promise<Map<string, string>> {
  labels ??= loadProviders().then(
    (providers) => new Map(providers.map((provider) => [provider.tool, provider.label])),
    () => {
      // Try again at the next look; the id stands in for the label until then.
      labels = null;
      return new Map<string, string>();
    },
  );
  return labels;
}

/** Forget the labels read, so the next look reads the registry again. */
export function forgetProviderLabels(): void {
  labels = null;
}
