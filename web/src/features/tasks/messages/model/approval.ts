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

/** The two choices of an approval request. */
export type ApprovalDecision = 'approve' | 'deny';
