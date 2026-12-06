// The guide's two requests. The guide itself runs in the browser: the server only keeps whether
// it has been seen, so a read says "unseen", "completed" or "skipped", and one write records how
// the guide ended.

import { getJson, writeJson } from '../../shared/api/http';

export type GuideStatus = 'unseen' | 'completed' | 'skipped';

/** How the guide ended: the user went through it, or left it. */
export type GuideOutcome = 'completed' | 'skipped';

/** `GET /api/onboarding` and the answer of the write. */
export interface GuideState {
  formatVersion: number;
  status: GuideStatus;
}

export function readGuide(): Promise<GuideState> {
  return getJson<GuideState>('/api/onboarding');
}

/** Records that the guide has been seen; the server then no longer offers it. */
export function markGuideSeen(outcome: GuideOutcome): Promise<GuideState> {
  return writeJson<GuideState>('POST', '/api/onboarding/seen', { outcome });
}
