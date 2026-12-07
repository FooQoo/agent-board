import type { Problem } from '../model/types';
import { BRAND } from '../brand';

/**
 * The one failure every request of the web app ends in: an answer that was not OK, or no answer
 * at all. `status` is 0 when the request never got an answer, and `code` then says why
 * (`network_error` or `timeout`). For an answer, `code`, `detail` and `reason` are the server's
 * failure body `{"error":{"code","message","reason"}}` (null when the body is not one), and
 * `message` is its `reason`, or `Request failed (<status>)` when it gave none.
 */
export class HttpError extends Error {
  /** The server's `error.reason`, the sentence a person reads. */
  readonly reason: string | null;
  /** The server's `error.message`. */
  readonly detail: string | null;
  /** The whole answer, for a failure that carries more than the error, such as `currentStatus`. */
  readonly body: unknown;

  constructor(
    message: string,
    readonly status: number,
    readonly code: string | null,
    extra: { reason?: string | null; detail?: string | null; body?: unknown; cause?: unknown } = {},
  ) {
    super(message, extra.cause === undefined ? undefined : { cause: extra.cause });
    this.name = 'HttpError';
    this.reason = extra.reason ?? null;
    this.detail = extra.detail ?? null;
    this.body = extra.body ?? null;
  }

  /** The project does not exist (it was deleted, or the URL names an unknown ID). */
  get projectNotFound(): boolean {
    return this.status === 404 && this.code === 'project_not_found';
  }

  /** A refusal (4xx) that asking again will not change. */
  get final(): boolean {
    return this.status >= 400 && this.status < 500;
  }
}

export const STALE_PAGE_EVENT = `${BRAND.id}:stale-page`;

/**
 * The reason to show for a failed request: the server's reason, or an empty string when it gave
 * none or never answered.
 */
export function reasonOf(error: unknown): string {
  return error instanceof HttpError ? (error.reason ?? '') : '';
}

/**
 * For a call whose caller only needs to know whether it was accepted: `null` when it was, else the
 * server's reason (an empty string when it gave none or never answered).
 */
export async function refusalOf(call: Promise<unknown>): Promise<string | null> {
  try {
    await call;
    return null;
  } catch (cause) {
    if (cause instanceof HttpError) return cause.reason ?? '';
    throw cause;
  }
}

/** Extract the invalid file and field from a `file_invalid` write response. */
export function problemOf(error: unknown): Problem | null {
  if (!(error instanceof HttpError) || error.code !== 'file_invalid') return null;
  const file = (error.detail ?? '').replace(/ is not valid\.$/, '');
  const reason = error.message;
  const separator = reason.indexOf(': ');
  if (separator === -1) return { file, field: '', reason };
  return { file, field: reason.slice(0, separator), reason: reason.slice(separator + 2) };
}
