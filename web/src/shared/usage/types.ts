/** The tokens one provider reported for a run, or the sum of several runs. */
export interface UsageTokens {
  input: number;
  output: number;
  cacheRead: number;
  cacheWrite: number;
  thought: number;
  total: number;
}

/** A cost exactly as the provider reported it; `currency` may be a unit that is not an ISO code. */
export interface UsageCost {
  amount: number;
  currency: string;
}

/** What the providers reported for a card, an epic, or one run. */
export interface Usage {
  tokens: UsageTokens;
  /** Empty when the provider gave no cost. A cost is never estimated. */
  costs: UsageCost[];
  recordedAttempts: number;
  unrecordedAttempts: number;
}

/** One run of a card with its usage; `usage` is null when the run reported nothing. */
export interface RunUsage {
  run: number;
  workId: number;
  startedAt: string;
  endedAt?: string;
  usage: Usage | null;
}

/** `GET …/tasks/{id}/usage`. */
export interface TaskUsage {
  usage: Usage | null;
  runs: RunUsage[];
}

/** `GET …/epics/{id}/usage`: the epic's cards, the epic's own run, and both together. */
export interface EpicUsage {
  total: Usage | null;
  cards: Usage | null;
  run: Usage | null;
  cardCount: number;
}
