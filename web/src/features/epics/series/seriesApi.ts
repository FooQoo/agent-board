import { authHeaders } from '../../../shared/api/http';

/** Why a series stopped; `kind` is one of the codes the server records. */
export interface SeriesStop {
  kind: string;
  taskId: number | null;
  message: string;
}

/** The series of an epic: its Todo cards run one after another in wave order. */
export interface EpicSeries {
  state: 'idle' | 'running' | 'stopped';
  stop: SeriesStop | null;
  nextTaskId: number | null;
  activeTaskIds: number[];
  /** The next card is ready but every session slot is taken. */
  waitingForSlot: boolean;
  startedTaskIds: number[];
  updatedAt: number | null;
}

export const NO_SERIES: EpicSeries = {
  state: 'idle',
  stop: null,
  nextTaskId: null,
  activeTaskIds: [],
  waitingForSlot: false,
  startedTaskIds: [],
  updatedAt: null,
};

const seriesPath = (projectId: string, epicId: string) =>
  `/api/projects/${encodeURIComponent(projectId)}/epics/${encodeURIComponent(epicId)}/series`;

async function call(
  method: 'GET' | 'POST',
  path: string,
): Promise<{ series: EpicSeries } | { error: string }> {
  try {
    const response = await fetch(path, {
      method,
      cache: 'no-store',
      headers: { Accept: 'application/json', ...authHeaders() },
      body: method === 'POST' ? '{}' : undefined,
    });
    const body = (await response.json().catch(() => null)) as
      | (Partial<EpicSeries> & { error?: { reason?: string } | string })
      | null;
    if (!response.ok || !body || typeof body.state !== 'string') {
      const error = body?.error;
      return { error: (typeof error === 'string' ? error : error?.reason) ?? '' };
    }
    return { series: { ...NO_SERIES, ...body } as EpicSeries };
  } catch {
    return { error: '' };
  }
}

export const fetchSeries = (projectId: string, epicId: string) =>
  call('GET', seriesPath(projectId, epicId));

/** One press: starts the series, or continues a stopped one. There is no confirmation. */
export const startSeries = (projectId: string, epicId: string) =>
  call('POST', `${seriesPath(projectId, epicId)}/start`);

/** Stops the running card and marks the whole series stopped. */
export const stopSeries = (projectId: string, epicId: string) =>
  call('POST', `${seriesPath(projectId, epicId)}/stop`);
