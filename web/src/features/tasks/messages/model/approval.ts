import { OTHER_CHOICE_ID } from '../../answer/decisionAnswerView';

/** What a person decides when a chat asks to become an orchestrator; the question's text names the rest. */
export interface MessageApproval {
  tool: string;
  workingFolder: string;
  sessionLabel: string;
  phrase: string;
  expiresAt: string;
}

export function approvalOf(value: unknown): MessageApproval | null {
  if (typeof value !== 'object' || value === null) return null;
  const a = value as Record<string, unknown>;
  const field = (key: string) => (typeof a[key] === 'string' ? (a[key] as string) : null);
  const [tool, workingFolder, sessionLabel, phrase, expiresAt] = [
    field('tool'),
    field('workingFolder'),
    field('sessionLabel'),
    field('phrase'),
    field('expiresAt'),
  ];
  if (!tool || workingFolder === null || sessionLabel === null || !phrase || !expiresAt)
    return null;
  return { tool, workingFolder, sessionLabel, phrase, expiresAt };
}

/** The two routes of an approval request: approving, and denying. */
export type ApprovalDecision = 'approve' | 'deny';

/** The route and body that carry a choice of an approval request: `other` denies and keeps the note. */
export function approvalRoute(
  choiceId: string,
  text: string,
): { decision: ApprovalDecision; note?: string } | null {
  if (choiceId === 'approve') return { decision: 'approve' };
  if (choiceId === 'deny') return { decision: 'deny' };
  if (choiceId === OTHER_CHOICE_ID) return { decision: 'deny', note: text.trim() };
  return null;
}
