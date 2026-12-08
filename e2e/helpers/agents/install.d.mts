export const scriptsDir: string;

export interface Launch {
  agent: 'claude' | 'codex' | 'provider';
  args: string[];
  cwd: string;
  resumed: boolean;
  session: string;
}

export interface FakeAgents {
  bin: string;
  state: string;
  env: { PATH: string };
  providerCommand: string;
  useScript(name: string, agent?: 'claude' | 'codex' | 'provider'): void;
  signal(name: string): void;
  hasMark(name: string): boolean;
  pid(name: string): number | undefined;
  output(name: string): { code: number; stdout: string; stderr: string } | undefined;
  launches(agent?: 'claude' | 'codex' | 'provider'): Launch[];
  messages(agent?: 'claude' | 'codex' | 'provider'): { agent: string; text: string }[];
  pluginLog(agent: 'claude' | 'codex'): string[];
  reset(): void;
}

export function installFakeAgents(dir: string, options?: { binary?: string; version?: string }): FakeAgents;
