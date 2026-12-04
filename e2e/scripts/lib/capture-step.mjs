// Names the capture and the element when a capture step fails, so a missing element reads
// "docs-screenshots: guide/ask-ai [en]: the element getByRole('button', { name: 'Ask AI' }) is missing or not ready",
// and not a bare "Timeout 5000ms exceeded".
//
//   const track = captureTracker('docs-screenshots', locale);
//   try {
//     track.at('guide/ask-ai');   // the image or scene the next steps belong to
//     ...
//   } catch (error) { throw track.fail(error); }
//
// Playwright's own errors name the locator they were waiting for ("Locator: ..." or "waiting for ..."); the message
// keeps that, the first line of the original error, and the original error as `cause`.

const wrapped = Symbol('captureFailure');

/** The locator a Playwright error names, or undefined for an error that is not about an element. */
export function elementOf(message) {
  const named = message.match(/^\s*Locator:\s*(.+)$/m)?.[1];
  if (named) return named.trim();
  return message.match(/waiting for (\S.*?)(?:\s+to be\b|\n|$)/)?.[1]?.trim();
}

/** The error to throw for `error`, raised in `capture` at `step` (`label` adds the language, for example `en`). */
export function captureFailure(capture, step, label, error) {
  if (error?.[wrapped]) return error;
  const message = String(error?.message ?? error);
  const where = `${capture}: ${step}${label ? ` [${label}]` : ''}`;
  const element = elementOf(message);
  const first = message.split('\n').find((line) => line.trim() !== '') ?? message;
  const failure = new Error(
    element
      ? `${where}: the element ${element} is missing or not ready (${first.trim()})`
      : `${where}: ${first.trim()}`,
    { cause: error },
  );
  failure[wrapped] = true;
  return failure;
}

/**
 * Tracks which capture is running. `at(step)` marks the start of one; `fail(error)` returns the error to throw, naming
 * the capture, the step the failure happened in, and the element.
 */
export function captureTracker(capture, label) {
  let step = 'setup';
  return {
    at(next) { step = next; },
    fail: (error) => captureFailure(capture, step, label, error),
  };
}
