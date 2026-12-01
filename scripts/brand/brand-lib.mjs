// Shared helpers of the brand scripts: the definition, the tracked files, and templates.
//
// The definition is brand.toml at the repository root: flat `key = "value"` lines. Every
// script here reads it instead of writing a name out.
import { execFileSync } from 'node:child_process';
import { lstatSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

export const KEYS = [
  'name',
  'short_name',
  'command',
  'crate',
  'id',
  'env_prefix',
  'data_dir',
  'db_file',
  'storage_format',
  'header_prefix',
  'marker',
  'plugin',
  'marketplace',
  'skill',
  'repository',
  'formula',
  'signing_identifier',
  'keychain_service',
];

/** The values of brand.toml (or of `definition`, a file), plus the names derived from them. */
export function loadBrand(definition) {
  const text = readFileSync(definition ?? join(ROOT, 'brand.toml'), 'utf8');
  const values = {};
  for (const line of text.split('\n')) {
    const match = line.match(/^\s*([a-z_]+)\s*=\s*"(.*)"\s*$/);
    if (match) values[match[1]] = match[2];
  }
  const missing = KEYS.filter((key) => !(key in values));
  if (missing.length > 0) throw new Error(`brand.toml is missing: ${missing.join(', ')}`);
  values.repo_name = values.repository.split('/')[1];
  values.version = packageVersion();
  return values;
}

/** The version of the Cargo package. */
export function packageVersion() {
  const manifest = readFileSync(join(ROOT, 'Cargo.toml'), 'utf8');
  const match = manifest.match(/^version = "(.*)"$/m);
  if (!match) throw new Error('Cargo.toml has no version');
  return match[1];
}

/** `text` with every `@@key@@` replaced by the brand's value. */
export function render(text, brand) {
  return text.replace(/@@([a-z_]+)@@/g, (_, key) => {
    if (!(key in brand)) throw new Error(`unknown template key @@${key}@@`);
    return brand[key];
  });
}

/** Every tracked path, relative to the root, that still exists. */
export function trackedFiles() {
  const out = execFileSync('git', ['ls-files', '-z'], { cwd: ROOT, maxBuffer: 1 << 28 });
  return out
    .toString('utf8')
    .split('\0')
    .filter((name) => name !== '')
    .filter((name) => {
      try {
        lstatSync(join(ROOT, name));
        return true;
      } catch {
        return false;
      }
    });
}

const decoder = new TextDecoder('utf-8', { fatal: true });

/** The text of a file, or null for a binary file, a link, or a folder. */
export function readText(path) {
  const info = lstatSync(path);
  if (info.isSymbolicLink() || !info.isFile()) return null;
  try {
    return decoder.decode(readFileSync(path));
  } catch {
    return null;
  }
}
