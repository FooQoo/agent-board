import { authHeaders } from '../../shared/api/http';
import type {
  RuntimeChangeRequest,
  RuntimeEvent,
  RuntimeSummary,
  RuntimeWakeupReport,
  RuntimeWorkItem,
  RuntimeWorkKind,
  RuntimeWorkResults,
} from './model';

export class RuntimeApiError extends Error {
  constructor(
    readonly status: number,
    message?: string,
  ) {
    super(message ?? `Agent Board API request failed (${status})`);
  }
}

async function requestJson<T>(
  url: string,
  init: RequestInit,
  fetcher: typeof fetch = fetch,
): Promise<T> {
  let response: Response;
  try {
    response = await fetcher(url, { cache: 'no-store', ...init });
  } catch {
    throw new RuntimeApiError(0);
  }
  const payload = await response.json().catch(() => null);
  if (!response.ok || payload === null) {
    const detail =
      payload && typeof payload === 'object' && 'error' in payload
        ? String((payload as { error: unknown }).error)
        : undefined;
    throw new RuntimeApiError(response.status, detail);
  }
  return payload as T;
}

function postInit(body: unknown): RequestInit {
  return {
    method: 'POST',
    headers: {
      Accept: 'application/json',
      'Content-Type': 'application/json',
      ...authHeaders(),
    },
    body: JSON.stringify(body),
  };
}

export function loadRuntimeSummary(
  projectId: string,
  fetcher: typeof fetch = fetch,
): Promise<RuntimeSummary> {
  return requestJson<RuntimeSummary>(
    `/api/runtime/projects/${encodeURIComponent(projectId)}/summary`,
    { headers: { Accept: 'application/json' } },
    fetcher,
  );
}

export function createRuntimeWork(
  projectId: string,
  input: {
    workspace: string;
    kind: RuntimeWorkKind;
    parent_epic_id?: number | null;
    title: string;
    rank?: number;
  },
  fetcher: typeof fetch = fetch,
): Promise<RuntimeWorkItem> {
  return requestJson<RuntimeWorkItem>(
    `/api/runtime/projects/${encodeURIComponent(projectId)}/work`,
    postInit(input),
    fetcher,
  );
}

export function approveRuntimePlan(
  workId: number,
  revisionId: number,
  authorizedBy: string,
  fetcher: typeof fetch = fetch,
): Promise<unknown> {
  return requestJson(
    `/api/runtime/work/${workId}/approve-plan`,
    postInit({ revision_id: revisionId, authorized_by: authorizedBy }),
    fetcher,
  );
}

export function authorizeRuntimeDirect(
  workId: number,
  brief: string,
  authorizedBy: string,
  fetcher: typeof fetch = fetch,
): Promise<unknown> {
  return requestJson(
    `/api/runtime/work/${workId}/authorize-direct`,
    postInit({ brief, authorized_by: authorizedBy }),
    fetcher,
  );
}

export function submitRuntimeChangeRequest(
  workId: number,
  body: string,
  fetcher: typeof fetch = fetch,
): Promise<RuntimeChangeRequest> {
  return requestJson<RuntimeChangeRequest>(
    `/api/runtime/work/${workId}/change-requests`,
    postInit({ body }),
    fetcher,
  );
}

export function answerRuntimeQuestion(
  questionId: number,
  answer: string,
  answeredBy: string,
  fetcher: typeof fetch = fetch,
): Promise<unknown> {
  return requestJson(
    `/api/runtime/questions/${questionId}/answer`,
    postInit({ answer, answered_by: answeredBy }),
    fetcher,
  );
}

export function loadRuntimeResults(
  workId: number,
  fetcher: typeof fetch = fetch,
): Promise<RuntimeWorkResults> {
  return requestJson<RuntimeWorkResults>(
    `/api/runtime/work/${workId}/results`,
    { headers: { Accept: 'application/json' } },
    fetcher,
  );
}

export function reviseRuntimeResult(
  resultId: number,
  body: string,
  fetcher: typeof fetch = fetch,
): Promise<RuntimeChangeRequest> {
  return requestJson<RuntimeChangeRequest>(
    `/api/runtime/results/${resultId}/revise`,
    postInit({ body }),
    fetcher,
  );
}

export function enterRuntimeSleep(fetcher: typeof fetch = fetch): Promise<{ sleeping: boolean }> {
  return requestJson('/api/runtime/sleep/enter', postInit({}), fetcher);
}

export function wakeRuntimeSleep(fetcher: typeof fetch = fetch): Promise<RuntimeWakeupReport> {
  return requestJson('/api/runtime/sleep/wake', postInit({}), fetcher);
}

export interface RuntimeEventStream {
  close(): void;
}

/** Subscribes to post-commit Agent Board SSE events and invokes `onResync` on reconnect/lag. */
export function subscribeRuntimeEvents(
  onEvent: (event: RuntimeEvent) => void,
  onResync: () => void,
  createSource: (url: string) => EventSource = (url) => new EventSource(url),
): RuntimeEventStream {
  const source = createSource('/api/runtime/events');
  const eventTypes = [
    'work_created',
    'plan_approved',
    'direct_authorized',
    'change_request_received',
    'question_answered',
    'sleep_entered',
    'sleep_woken',
  ];
  for (const kind of eventTypes) {
    source.addEventListener(kind, (raw) => {
      const data = (raw as MessageEvent).data;
      try {
        onEvent(JSON.parse(String(data)) as RuntimeEvent);
      } catch {
        onResync();
      }
    });
  }
  source.addEventListener('resync', () => onResync());
  source.onerror = () => onResync();
  return { close: () => source.close() };
}
