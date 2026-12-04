import type { ApiError, ProjectId } from './contracts';
import { headerName, metaName } from '../brand';

const TOKEN_META = metaName('token');

/** The server puts the session token for writes into the token `<meta>` of the page. */
export function readToken(): string {
  const meta = document.querySelector<HTMLMetaElement>(`meta[name="${TOKEN_META}"]`);
  return meta?.content ?? '';
}

let csrfToken = '';

/** Keeps the CSRF token of the passcode session, or forgets it with `''`. Memory only. */
export function setCsrfToken(token: string): void {
  csrfToken = token;
}

/** The CSRF token of the passcode session, `''` when there is none. */
export function readCsrfToken(): string {
  return csrfToken;
}

/**
 * The credential a write sends. The local page carries the board's token and sends it. A page that
 * came through the ngrok entrance carries none: its session cookie authenticates, and a write adds
 * the session's CSRF token.
 */
export function authHeaders(): Record<string, string> {
  const token = readToken();
  if (token === '' && csrfToken !== '') return { [headerName('csrf')]: csrfToken };
  return { [headerName('token')]: token };
}

/** The extra header a preferences save sends through the ngrok entrance; none on the local page. */
export function csrfHeaders(): Record<string, string> {
  return readToken() === '' && csrfToken !== '' ? { [headerName('csrf')]: csrfToken } : {};
}

/** A failed read. `status` is 0 when the request never got an answer. */
export class FetchError extends Error {
  constructor(
    message: string,
    readonly status: number,
    readonly code: string | null,
  ) {
    super(message);
  }

  /** The project does not exist (it was deleted, or the URL names an unknown ID). */
  get projectNotFound(): boolean {
    return this.status === 404 && this.code === 'project_not_found';
  }
}

export async function getJson<T>(path: string): Promise<T> {
  const response = await fetch(path, {
    headers: { Accept: 'application/json' },
    cache: 'no-store',
  });
  if (!response.ok) {
    let code: string | null = null;
    try {
      code = ((await response.json()) as Partial<ApiError>).error?.code ?? null;
    } catch {
      // The body was not JSON.
    }
    throw new FetchError(
      `GET ${path} failed with status ${response.status}`,
      response.status,
      code,
    );
  }
  return (await response.json()) as T;
}

/**
 * The `reason` of the server's failure body `{"error":{"code","message","reason"}}`, or null
 * when the body is not one.
 */
export function failureReason(body: unknown): string | null {
  if (typeof body !== 'object' || body === null) return null;
  const error = (body as { error?: unknown }).error;
  if (typeof error !== 'object' || error === null) return null;
  const reason = (error as { reason?: unknown }).reason;
  return typeof reason === 'string' ? reason : null;
}

export function projectPath(projectId: ProjectId): string {
  return `/api/projects/${encodeURIComponent(projectId)}`;
}
