import { PlayIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import type { TaskSummary } from '../../../shared/api/contracts';
import { loadAgents } from '../../../shared/api/agents';
import { authHeaders } from '../../../shared/api/http';

/**
 * Whether the task's agent has a tool, which is what runs the task. `null` while the agents
 * load, and `false` when they fail to load, so the button stays hidden in both cases.
 */
function useAgentHasTool(projectId: string | null, agentId: string | undefined) {
  const [hasTool, setHasTool] = useState<{ key: string; value: boolean } | null>(null);
  const key = `${projectId}:${agentId}`;
  useEffect(() => {
    if (!projectId || !agentId) return;
    let active = true;
    void loadAgents(projectId).then(
      (agents) => {
        if (active) {
          setHasTool({ key, value: agents.some((a) => a.id === agentId && a.tool !== null) });
        }
      },
      () => {
        if (active) setHasTool({ key, value: false });
      },
    );
    return () => {
      active = false;
    };
  }, [key, projectId, agentId]);
  return hasTool?.key === key ? hasTool.value : null;
}

export function RunTaskButton({
  projectId,
  task,
  disabled,
  compact = false,
}: {
  projectId: string | null;
  task: TaskSummary;
  disabled?: boolean;
  compact?: boolean;
}) {
  const { i18n } = useTranslation();
  const ja = i18n.language.startsWith('ja');
  const [state, setState] = useState<'idle' | 'sending' | 'queued' | 'error'>('idle');
  const [reason, setReason] = useState<string | null>(null);
  const hasTool = useAgentHasTool(projectId, task.assignedAgent?.id);
  if (
    !projectId ||
    hasTool !== true ||
    task.draft !== null ||
    task.assignee !== 'ai' ||
    (task.taskStatus !== 'todo' && task.taskStatus !== 'doing')
  ) {
    return null;
  }

  const runNow = async () => {
    setState('sending');
    setReason(null);
    try {
      const response = await fetch(
        `/api/projects/${encodeURIComponent(projectId)}/tasks/${task.id}/run`,
        {
          method: 'POST',
          cache: 'no-store',
          headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            ...authHeaders(),
          },
          body: '{}',
        },
      );
      if (response.ok) {
        setState('queued');
      } else {
        const body = (await response.json().catch(() => null)) as { error?: string } | null;
        setReason(body?.error ?? null);
        setState('error');
      }
    } catch {
      setState('error');
    }
  };

  const label =
    state === 'sending'
      ? ja
        ? '起動中…'
        : 'Starting…'
      : state === 'queued'
        ? ja
          ? '実行開始'
          : 'Started'
        : state === 'error'
          ? (reason ?? (ja ? '起動不可' : 'Blocked'))
          : ja
            ? '今すぐ実行'
            : 'Run now';

  return (
    <Button
      type="button"
      size="s"
      className={compact ? 'h-6 gap-1 px-2 text-[11px] [&_svg]:size-3' : 'detail-btn'}
      title={reason ?? undefined}
      disabled={disabled || state === 'sending'}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={() => void runNow()}
    >
      <PlayIcon aria-hidden="true" />
      {label}
    </Button>
  );
}
