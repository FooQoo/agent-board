import { useCallback, useEffect, useRef, useState } from 'react';
import type { ProjectId } from '../../../shared/model/types';
import type { EditorAttachment } from '../../../shared/ui/editor/attachmentTypes';
import { withdrawMessage } from '../../../shared/model/messageRequest';
import type { LocalNote, NoteStage } from './noteDelivery';
import { type SendOutcome, sendNote } from './sendNote';

/** The stage the server's answer names for a note it took. */
function stageOfOutcome(outcome: Extract<SendOutcome, { ok: true }>): NoteStage {
  if (outcome.liveWorkId !== null) return 'live';
  if (outcome.resumedWorkId !== null) return 'resume';
  if (outcome.startedWorkId !== null) return 'brief';
  if (outcome.plannedWorkId !== null) return 'plan';
  return 'queued';
}

/**
 * Sends notes with a bubble that shows at once. The bubble says "sending" until the server answers
 * or the run log shows the note, then the stage it reached, and goes when the note is in the card's
 * list (read again by `refresh`); `joinNotes` keeps it one bubble throughout. A note the server
 * refused stays as a bubble with the reason and can be sent again; so does one it stored but could
 * not hand to the agent, which is taken back first, so the card does not get it twice.
 */
export function useNoteSender(
  projectId: ProjectId,
  taskId: number,
  hooks: {
    /** Reads the card's notes again, so a sent note is there before its bubble goes. */
    refresh: () => Promise<void>;
    /** The server took the note; `outcome` tells which run got it. */
    onSent?: (outcome: Extract<SendOutcome, { ok: true }>) => void;
  },
): {
  locals: readonly LocalNote[];
  send: (text: string, images?: readonly EditorAttachment[]) => Promise<void>;
  retry: (localId: string) => Promise<void>;
  dismiss: (localId: string) => void;
} {
  const [locals, setLocals] = useState<LocalNote[]>([]);
  const counter = useRef(0);
  // What each note being sent holds, to send again, and the addresses of its pictures to free.
  const sent = useRef(new Map<string, { images: readonly EditorAttachment[]; urls: string[] }>());
  const held = useRef(hooks);
  held.current = hooks;

  const patch = useCallback((localId: string, change: Partial<LocalNote>) => {
    setLocals((all) => all.map((l) => (l.localId === localId ? { ...l, ...change } : l)));
  }, []);
  const drop = useCallback((localId: string) => {
    for (const url of sent.current.get(localId)?.urls ?? []) URL.revokeObjectURL(url);
    sent.current.delete(localId);
    setLocals((all) => all.filter((l) => l.localId !== localId));
  }, []);

  const deliver = useCallback(
    async (localId: string, text: string) => {
      const outcome = await sendNote(
        projectId,
        taskId,
        text,
        sent.current.get(localId)?.images ?? [],
      );
      if (!outcome.ok) {
        patch(localId, { failure: outcome.error, noteId: null });
        return;
      }
      if (outcome.deliveryRefused !== null) {
        patch(localId, { failure: outcome.deliveryRefused, noteId: outcome.noteId });
        await held.current.refresh();
        return;
      }
      // From here the bubble is the stored note: its log event or its place in the list takes it
      // over by id, whichever comes first, and it never says "sending" again.
      patch(localId, { noteId: outcome.noteId, confirmed: stageOfOutcome(outcome) });
      await held.current.refresh();
      drop(localId);
      held.current.onSent?.(outcome);
    },
    [projectId, taskId, patch, drop],
  );

  const send = useCallback(
    async (text: string, images: readonly EditorAttachment[] = []) => {
      counter.current += 1;
      const localId = `${Date.now().toString(36)}-${counter.current}`;
      // The composer frees its own pictures when it is cleared, so the bubble keeps copies.
      const shown = images.flatMap((image) =>
        image.file ? [{ name: image.name, url: URL.createObjectURL(image.file) }] : [],
      );
      sent.current.set(localId, { images, urls: shown.map((s) => s.url) });
      setLocals((all) => [
        ...all,
        {
          localId,
          text,
          sentAt: Date.now(),
          failure: null,
          noteId: null,
          confirmed: null,
          images: shown,
        },
      ]);
      await deliver(localId, text);
    },
    [deliver],
  );

  const retry = useCallback(
    async (localId: string) => {
      const local = locals.find((l) => l.localId === localId);
      if (!local || local.failure === null) return;
      patch(localId, { failure: null });
      if (local.noteId !== null) {
        try {
          await withdrawMessage(projectId, local.noteId);
        } catch {
          // Already picked up by the agent: it has the note, so only the stale reason goes.
          await held.current.refresh();
          drop(localId);
          return;
        }
      }
      await deliver(localId, local.text);
    },
    [locals, projectId, patch, drop, deliver],
  );

  useEffect(() => {
    const held = sent.current;
    return () => {
      for (const entry of held.values()) for (const url of entry.urls) URL.revokeObjectURL(url);
    };
  }, []);

  return { locals, send, retry, dismiss: drop };
}
