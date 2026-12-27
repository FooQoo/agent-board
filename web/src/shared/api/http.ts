// The one way the web app talks to the server. Every read and write goes through `request` (or a
// helper built on it): it adds the credential and the language, turns a failed answer or a missing
// answer into an `HttpError`, and tells the page when its build is out of date.

import type { ProjectId } from '../model/types';
import { HttpError, STALE_PAGE_EVENT } from './errors';
import { headerName, metaName } from '../brand';
import { i18n } from '../i18n';

export { HttpError } from './errors';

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

/**
 * The credential a request sends. The local page carries the board's token and sends it. A page
 * that came through the remote entrance carries none: its session cookie authenticates, and a write
 * adds the session's CSRF token.
 */
export function authHeaders(): Record<string, string> {
  const token = readToken();
  if (token === '' && csrfToken !== '') return { [headerName('csrf')]: csrfToken };
  return { [headerName('token')]: token };
}

/** The language the server writes its reasons in: the page's. */
function languageHeader(): Record<string, string> {
  return { [headerName('language')]: i18n.resolvedLanguage === 'ja' ? 'ja' : 'en' };
}

export type Method = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';

export interface RequestOptions {
  method?: Method;
  /** A body sent as JSON. */
  json?: unknown;
  /** A body sent as a multipart form. */
  form?: FormData;
  /** The `Accept` header; JSON by default. */
  accept?: string;
  /** Headers added after the credential and the language, such as another endpoint's credential. */
  headers?: Record<string, string>;
  signal?: AbortSignal;
  /** Gives up after this long with the `timeout` failure. */
  timeoutMs?: number;
  /** `manual` leaves a redirect as an unreadable answer instead of following it. */
  redirect?: RequestRedirect;
}

/** Listeners told about every answer: the remote session watches for a 401. */
const answerListeners = new Set<(path: string, status: number) => void>();

/** Be told the path and status of every answer. Returns the function that stops it. */
export function watchAnswers(listener: (path: string, status: number) => void): () => void {
  answerListeners.add(listener);
  return () => {
    answerListeners.delete(listener);
  };
}

/**
 * Sends one request and resolves to the answer, whatever its status. A request that gets no
 * answer rejects with an `HttpError` of status 0 (`network_error`, or `timeout`); one the caller
 * aborted rejects with the abort reason.
 */
export async function fetchAnswer(path: string, options: RequestOptions = {}): Promise<Response> {
  const method = options.method ?? 'GET';
  const external = options.signal;
  if (external?.aborted) throw external.reason ?? new DOMException('Aborted', 'AbortError');
  const controller = options.timeoutMs === undefined ? null : new AbortController();
  const abortFromCaller = () => controller?.abort(external?.reason);
  if (controller) external?.addEventListener('abort', abortFromCaller, { once: true });
  let timedOut = false;
  const timer =
    controller === null
      ? undefined
      : setTimeout(() => {
          timedOut = true;
          controller.abort();
        }, options.timeoutMs);
  try {
    const response = await fetch(path, {
      method,
      cache: 'no-store',
      redirect: options.redirect,
      signal: controller?.signal ?? external,
      headers: {
        Accept: options.accept ?? 'application/json',
        ...(options.json === undefined ? {} : { 'Content-Type': 'application/json' }),
        ...authHeaders(),
        ...languageHeader(),
        ...options.headers,
      },
      body: options.form ?? (options.json === undefined ? undefined : JSON.stringify(options.json)),
    });
    for (const listener of [...answerListeners]) listener(path, response.status);
    return response;
  } catch (cause) {
    if (external?.aborted) throw external.reason ?? cause;
    throw new HttpError(
      cause instanceof Error && cause.message ? cause.message : 'Network request failed.',
      0,
      timedOut ? 'timeout' : 'network_error',
      { cause },
    );
  } finally {
    clearTimeout(timer);
    external?.removeEventListener('abort', abortFromCaller);
  }
}

/**
 * The failure of an answer that was not OK, read from its body. A `page_out_of_date` refusal also
 * tells the page that its build is out of date.
 */
export async function failureOf(response: Response): Promise<HttpError> {
  const body: unknown = await response.json().catch(() => null);
  const error = (body as { error?: unknown } | null)?.error;
  const fields = typeof error === 'object' && error !== null ? error : {};
  const text = (key: string) => {
    const value = (fields as Record<string, unknown>)[key];
    return typeof value === 'string' ? value : null;
  };
  const code = text('code');
  const reason = text('reason');
  if (code === 'page_out_of_date') window.dispatchEvent(new Event(STALE_PAGE_EVENT));
  return new HttpError(reason ?? `Request failed (${response.status})`, response.status, code, {
    reason,
    detail: text('message'),
    body,
  });
}

/** Sends one request and resolves to its OK answer; any other answer rejects with its `HttpError`. */
export async function request(path: string, options: RequestOptions = {}): Promise<Response> {
  const response = await fetchAnswer(path, options);
  if (!response.ok) throw await failureOf(response);
  return response;
}

/** The JSON of an OK answer, or `undefined` when it has no body (204). */
async function jsonOf<T>(response: Response): Promise<T> {
  const text = await response.text();
  if (text === '') return undefined as T;
  try {
    return JSON.parse(text) as T;
  } catch (cause) {
    throw new HttpError(
      `Request failed (${response.status})`,
      response.status,
      'unexpected_response',
      {
        cause,
      },
    );
  }
}

/** Reads JSON. */
export async function getJson<T>(path: string, options: Omit<RequestOptions, 'method'> = {}) {
  return jsonOf<T>(await request(path, options));
}

/** Sends a write with a JSON body (or none) and resolves to the JSON it answers. */
export async function writeJson<T>(method: Exclude<Method, 'GET'>, path: string, value?: unknown) {
  return jsonOf<T>(await request(path, { method, json: value }));
}

/** Sends a multipart form and resolves to the JSON it answers. */
export async function sendForm<T>(method: Exclude<Method, 'GET'>, path: string, form: FormData) {
  return jsonOf<T>(await request(path, { method, form }));
}

export function projectPath(projectId: ProjectId): string {
  return `/api/projects/${encodeURIComponent(projectId)}`;
}
