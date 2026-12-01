import type { AcceptanceItem, Assignee } from '../../../shared/api/contracts';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';

export interface ActionDialogData {
  requestId?: string;
  title?: string;
  /** The whole TASK.md or EPIC.md text, frontmatter included (a file that cannot be read is edited this way). */
  description?: string;
  /** The body without its frontmatter, saved with `acceptance`. */
  body?: string;
  acceptance?: AcceptanceItem[];
  assignee?: Assignee;
  /** Create: the card is made a draft once it is added. */
  draft?: 'human';
  /** Edit only: hand the card back to the agents in the same step. */
  finalize?: boolean;
  attachments?: EditorAttachment[];
  removedAttachmentIds?: string[];
  /** Ask AI: the Markdown text of the request; its images are in `attachments`. */
  requestText?: string;
  /** Ask AI: the card the request is for; absent for a request with no card. */
  targetTaskId?: number;
  ifAwaiting?: 'withdraw';
  stop?: boolean;
  implement?: boolean;
  /** Ask AI, with no card: the agent that plans it, when one other than the default was chosen. */
  agentId?: string;
}
