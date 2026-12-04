/** A bare version number, such as `3.2.0`, `3.2`, or `3.2.0-rc.1`: digits first, no leading `v`. */
const BARE_NUMBER = /^\d+(?:\.\d+)*(?:[-+][0-9A-Za-z.-]+)?$/;

/**
 * The name a version typed into the board's add field is listed under. A bare version number gets
 * a leading `v` (`3.2.0` becomes `v3.2.0`), so it names the same version as `v3.2.0`. Any other
 * name, one that already starts with `v` included, is kept as typed. Surrounding spaces are removed.
 */
export function versionName(input: string): string {
  const name = input.trim();
  return BARE_NUMBER.test(name) ? `v${name}` : name;
}
