export interface FakeAgents {
  bin: string;
  state: string;
  env: { PATH: string };
  pluginLog(agent: 'claude' | 'codex'): string[];
}

export function installFakeAgents(dir: string, options?: { version?: string }): FakeAgents;
