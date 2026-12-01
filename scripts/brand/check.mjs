#!/usr/bin/env node
// Fail when a tracked file holds a name that brand.toml no longer defines.
//
// Usage: node scripts/brand/check.mjs [--summary] [--brand FILE]
//
// The names of the earlier brands are listed below. A name stops being checked while brand.toml
// itself uses it, so the check always rejects the names the definition does not hold. The
// database names that an existing file keeps (PROTECTED in rename-steps.mjs) are no hit. Files
// that may keep earlier names are listed in scripts/brand/allowlist.json with the reason:
// history (past release notes), the migration pages, and names that are still moving to the new
// brand. The list shrinks as the move proceeds, and ends with history and migration only.
//
// With --summary it prints the number of hits per file instead of every line. With --brand FILE
// it checks against another definition, to see what a rebrand to FILE would leave behind.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, loadBrand, readText, trackedFiles } from './brand-lib.mjs';
import { PROTECTED } from './rename-steps.mjs';

// label -> pattern. A hit is a name of an earlier brand.
const EARLIER_NAMES = {
  'product name': /Remote Agent Project|Remote-Agent-Project|remote_agent_project|RemoteAgentProject/,
  'repository or crate name': /remote-agent-project/,
  command: /(?<![A-Za-z0-9])rap(?![a-z])|Rap(?=[A-Z])/,
  'environment prefix or short name': /(?<![A-Za-z0-9])RAP(?![A-Za-z])/,
  'agpj command': /(?<![A-Za-z0-9])(?:agpj|AGPJ)(?![a-z])/,
  'agpj product name': /(?<!Remote )Agent Project/,
  'agpj data folder': /\.agent-project\b/,
};

const ALLOWLIST = join(ROOT, 'scripts', 'brand', 'allowlist.json');

/** The patterns of names the definition does not hold. */
function activePatterns(brand) {
  const values = Object.values(brand).filter((value) => typeof value === 'string');
  return Object.entries(EARLIER_NAMES).filter(
    ([, pattern]) => !values.some((value) => pattern.test(value)),
  );
}

function allowed(path, label, entries) {
  return entries.some((entry) => {
    const inPath = entry.paths.some((prefix) => path === prefix || path.startsWith(prefix));
    return inPath && (!entry.names || entry.names.includes(label));
  });
}

function main(argv) {
  const at = argv.indexOf('--brand');
  const brand = loadBrand(at >= 0 ? argv[at + 1] : undefined);
  const patterns = activePatterns(brand);
  const entries = JSON.parse(readFileSync(ALLOWLIST, 'utf8')).allow;
  for (const entry of entries) {
    if (!entry.reason || !entry.paths?.length) {
      console.error('check: every allowlist entry needs `paths` and a `reason`');
      return 2;
    }
  }
  const hits = [];
  for (const path of trackedFiles()) {
    const text = readText(join(ROOT, path));
    if (text === null) continue;
    const lines = text.split('\n');
    lines.forEach((line, index) => {
      // Stored names (see PROTECTED) are no hit.
      const seen = line.replace(PROTECTED, '');
      for (const [label, pattern] of patterns) {
        if (pattern.test(seen) && !allowed(path, label, entries)) {
          hits.push([path, index + 1, label, line.trim()]);
        }
      }
    });
  }
  if (hits.length === 0) return 0;
  if (argv.includes('--summary')) {
    const counts = new Map();
    for (const [path, , label] of hits) {
      const key = `${path}  [${label}]`;
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    for (const [key, count] of [...counts].sort()) console.log(`${String(count).padStart(5)}  ${key}`);
  } else {
    for (const [path, number, label, line] of hits) {
      console.log(`${path}:${number}: [${label}] ${line.slice(0, 160)}`);
    }
  }
  console.error(
    `check: ${hits.length} places hold names that brand.toml does not define.\n` +
      'Run `node scripts/brand/rename.mjs` or fix them by hand; history may be listed in ' +
      'scripts/brand/allowlist.json with a reason.',
  );
  return 1;
}

process.exit(main(process.argv.slice(2)));
