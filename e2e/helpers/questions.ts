import type { Page } from '@playwright/test';
import { phoneBar } from './answer';
import { askArgs, cliOk, decisionJson, mainProject, questionJson, resetBoard, type TaskJson } from './cli';
import { readBoardAfterReset, waitForSync } from './ui';

/** A card as `agboard show --json` prints it, with the history the answers are kept in. */
export interface ShownTask extends TaskJson {
  history: { at: string; reason: string }[];
}

/** One row of `agboard message ls --json`. */
export interface ListedMessage {
  id: string;
  body: string;
  status: string;
}

/** The card `id` of the main project as the CLI reads it from the files. */
export function show(id: number): ShownTask {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

/** The messages of one type, open or not, as the CLI lists them. */
export function messagesOf(type: 'question' | 'request'): ListedMessage[] {
  const out = cliOk(mainProject, ['message', 'ls', '--type', type, '--status', 'all', '--json']).stdout;
  return JSON.parse(out).messages;
}

/** The agent asks a question with the choices Plan A and Plan B on card `id` and does not wait; returns the question id. */
export function ask(id: number, question: string): string {
  return JSON.parse(cliOk(mainProject, ['--json', ...askArgs(id, decisionJson(question))]).stdout.split('\n')[0]).questions[0].id as string;
}

/** Like `ask`, for a question without choices, which is answered with a note alone. */
export function askNote(id: number, question: string): string {
  return JSON.parse(cliOk(mainProject, ['--json', ...askArgs(id, questionJson(question, []))]).stdout.split('\n')[0]).questions[0].id as string;
}

/**
 * Put the main project back to the board fixture and open it. The reset seed fixes the cards the specs of the
 * messages name: #12 is in Doing and waits on a question, #13 is in Doing and idle, #11 is running, #15 and #16 are
 * AI cards in Todo, and #8 is Done. Every test calls this first, so none sees the board of the test before.
 * On a phone-width window the screen has no status footer to wait on, so the wait is on the bottom bar.
 */
export async function openFreshBoard(page: Page): Promise<void> {
  resetBoard(mainProject);
  await page.goto('/');
  if ((page.viewportSize()?.width ?? 1280) < 768) {
    await phoneBar(page).waitFor();
    return;
  }
  await waitForSync(page);
  await readBoardAfterReset(page);
}
