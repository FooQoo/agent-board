// The keys of the query client's cache, built in one place, so that one key names one thing
// everywhere. A Detail is one query per section: a task has a `document`, a `history` and
// `results` key, an epic only a `document` key.
import type { ProjectId } from '../../model/types';
import type { DetailSection } from '../api/contracts';
import type { ResourceKey } from './types';

export const queryKeys = {
  /** Every Summary, of every project. */
  summaries: () => ['summary'] as const,
  /** The Summary of a project: the board's list of tasks and epics. */
  summary: (projectId: ProjectId) => ['summary', projectId] as const,
  /** One section of a task's or an epic's Detail. */
  detail: (key: ResourceKey, section: DetailSection) =>
    [key.kind, key.projectId, key.id, section] as const,
  /** Every Detail of a task or an epic of a project. */
  projectDetails: (projectId: ProjectId, kind: ResourceKey['kind']) => [kind, projectId] as const,
  /** The pages of a project's archive, read as one infinite query. */
  archive: (projectId: ProjectId | '') => ['archive', projectId] as const,
  /** The list of projects. */
  projects: () => ['projects'] as const,
  /** The results of a task (they are not part of a Detail stream). */
  taskResults: (projectId: ProjectId, taskId: number) =>
    ['task-results', projectId, taskId] as const,
  /** The token usage of a card, with one entry for each of its runs. */
  taskUsage: (projectId: ProjectId, taskId: number) => ['task-usage', projectId, taskId] as const,
  /** The token usage of an epic: its cards and its own run. */
  epicUsage: (projectId: ProjectId, epicId: string) => ['epic-usage', projectId, epicId] as const,
  /** The notes of a task's inbox with their delivery state. */
  taskNotes: (projectId: ProjectId, taskId: number) => ['task-notes', projectId, taskId] as const,
  /** The latest board run of a task, with whether a note can resume its session. */
  taskRun: (projectId: ProjectId, taskId: number) => ['task-run', projectId, taskId] as const,
  /** The planning run of a request that names no card. */
  requestRun: (projectId: ProjectId, requestId: string) =>
    ['request-run', projectId, requestId] as const,
  /** The run of an epic, as the footer of its log reads it. */
  epicRun: (projectId: ProjectId, epicId: string) => ['epic-run', projectId, epicId] as const,
  /** The periodic summaries of a project's messages. */
  messageSummaries: (projectId: ProjectId) => ['message-summaries', projectId] as const,
  /** The finished questions and requests of a project's messages. */
  messageSettled: (projectId: ProjectId) => ['message-settled', projectId] as const,
  /** One message of a project. */
  message: (projectId: ProjectId, messageId: string) => ['message', projectId, messageId] as const,
  /** The file list of a project's Docs. */
  docsTree: (projectId: ProjectId) => ['docs-tree', projectId] as const,
  /** One file of a project's Docs. */
  docsFile: (projectId: ProjectId, path: string) => ['docs-file', projectId, path] as const,
  /** The saved notification settings. */
  notificationSettings: () => ['notification-settings'] as const,
  /** The remote-access connection status. */
  connection: () => ['connection'] as const,
  /** The devices registered for remote access, read apart from the status. */
  connectionDevices: () => ['connection-devices'] as const,
  /** The registered agents of a project. */
  agents: (projectId: ProjectId) => ['agents', projectId] as const,
  /** Whether this browser can take push notifications, as the PC and the browser report it. */
  pushStatus: () => ['push-status'] as const,
};
