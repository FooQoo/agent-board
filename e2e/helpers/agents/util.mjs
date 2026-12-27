// Small pieces the fake agent CLIs share: where their state lives, and writing lines that are flushed before the
// process exits.

/** The folder the installer made for the fake CLIs (see install.mjs). */
export function stateDir() {
  const dir = process.env.AGBOARD_FAKE_STATE;
  if (!dir) throw new Error('AGBOARD_FAKE_STATE is not set; the fake CLIs are started through the wrappers that install.mjs writes');
  return dir;
}

/** Writes one JSON line to stdout. */
export function emit(value) {
  process.stdout.write(`${JSON.stringify(value)}\n`);
}

/** Ends the process after what it wrote has left the pipes. */
export function exitAfterFlush(code, stderrText) {
  const finish = () => process.stdout.write('', () => process.exit(code));
  if (stderrText) process.stderr.write(`${stderrText}\n`, finish);
  else finish();
}

/** Calls `onLine` with each non-empty line of `stream`, and `onEnd` when it ends. */
export function readLines(stream, onLine, onEnd) {
  let buffer = '';
  stream.setEncoding('utf8');
  stream.on('data', (chunk) => {
    buffer += chunk;
    let at = buffer.indexOf('\n');
    while (at >= 0) {
      const line = buffer.slice(0, at);
      buffer = buffer.slice(at + 1);
      if (line.trim() !== '') onLine(line);
      at = buffer.indexOf('\n');
    }
  });
  stream.on('end', () => {
    if (buffer.trim() !== '') onLine(buffer);
    onEnd();
  });
}
