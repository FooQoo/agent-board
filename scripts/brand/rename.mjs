#!/usr/bin/env node
// Rewrite the names of an earlier brand in tracked files, one step at a time.
//
// Usage: node scripts/brand/rename.mjs STEP [--dry-run]
//        node scripts/brand/rename.mjs --list
//
// After you change brand.toml and run generate.mjs, `check.mjs` lists what still names the
// earlier brand. A step of this script rewrites one kind of name in every tracked text file, in
// the same pass, so the next rebrand is a matter of writing the step's rules and reading the
// diff. Steps and rules live in rename-steps.mjs. History (past release notes) and this folder
// are never rewritten.
//
// A rule is [pattern, replacement, scope, extensions, path prefixes]. The scope tells where in a
// source file the rule applies: "all" (the default) is the whole file, "text" is only the
// strings and comments of a source file (and the whole of any other file), and "code" is only
// the code of a source file between its strings and comments. The extensions limit the rule to
// files with those suffixes, and the path prefixes to files below them.
//
// Names that a stored value still needs, such as the table names of an existing database, are
// protected: a step keeps them as they are. See PROTECTED in rename-steps.mjs.
import { execFileSync } from 'node:child_process';
import { existsSync, lstatSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, extname, join } from 'node:path';
import { ROOT, readText, trackedFiles } from './brand-lib.mjs';
import { MOVES, PROTECTED, SKIP_PREFIXES, STEPS } from './rename-steps.mjs';

const RUST = ['.rs'];
const JS = ['.ts', '.tsx', '.js', '.mjs', '.cjs', '.vue'];

const skipped = (path) =>
  SKIP_PREFIXES.some((prefix) => path === prefix || path.startsWith(prefix));

function protect(text) {
  const saved = [];
  const kept = text.replace(PROTECTED, (match) => {
    saved.push(match);
    return `\u0000${saved.length - 1}\u0000`;
  });
  return [kept, saved];
}

const restore = (text, saved) => text.replace(/\u0000(\d+)\u0000/g, (_, index) => saved[Number(index)]);

/** Split source text into [kind, text] pieces: "code" or "text" (a string or a comment). */
function segments(text, rust) {
  const out = [];
  const n = text.length;
  let i = 0;
  let start = 0;
  const cut = (end, kind) => {
    if (end > start) out.push([kind, text.slice(start, end)]);
    start = end;
  };
  const isWord = (c) => c !== undefined && /[A-Za-z0-9_]/.test(c);
  while (i < n) {
    const c = text[i];
    const next = text[i + 1];
    if (c === '/' && next === '/') {
      cut(i, 'code');
      const j = text.indexOf('\n', i);
      i = j < 0 ? n : j;
      cut(i, 'text');
    } else if (c === '/' && next === '*') {
      cut(i, 'code');
      const j = text.indexOf('*/', i + 2);
      i = j < 0 ? n : j + 2;
      cut(i, 'text');
    } else if (rust && (c === 'r' || c === 'b') && !isWord(text[i - 1]) && /^b?r#*"/.test(text.slice(i, i + 12))) {
      const open = text.slice(i).match(/^b?r(#*)"/);
      const closing = `"${open[1]}`;
      cut(i, 'code');
      const j = text.indexOf(closing, i + open[0].length);
      i = j < 0 ? n : j + closing.length;
      cut(i, 'text');
    } else if (c === '"' || (!rust && (c === "'" || c === '`'))) {
      cut(i, 'code');
      const quote = c;
      i += 1;
      while (i < n && text[i] !== quote && (rust || quote === '`' || text[i] !== '\n')) {
        i += text[i] === '\\' ? 2 : 1;
      }
      i += 1;
      cut(Math.min(i, n), 'text');
    } else if (rust && c === "'") {
      const m = text.slice(i).match(/^'(\\.[^']*|[^\\'])'/);
      if (m) {
        cut(i, 'code');
        i += m[0].length;
        cut(i, 'text');
      } else {
        i += 1;
      }
    } else {
      i += 1;
    }
  }
  cut(n, 'code');
  return out;
}

function replacer(pattern, replacement) {
  // A replacement with `$1` style references goes through the engine; any other text is literal.
  return /\$\d/.test(replacement) ? (text) => text.replace(pattern, replacement) : (text) => text.replace(pattern, () => replacement);
}

function compileRules(rules) {
  return rules.map(([pattern, replacement, scope = 'all', exts = null, paths = null]) => ({
    apply: replacer(new RegExp(pattern.source, `${pattern.flags.replace('m', '')}m`), replacement),
    scope,
    exts,
    paths,
  }));
}

function applyRules(text, path, rules) {
  const suffix = extname(path);
  const source = RUST.includes(suffix) || JS.includes(suffix);
  const [protectedText, saved] = protect(text);
  let result = protectedText;
  for (const rule of rules) {
    if (rule.paths && !rule.paths.some((prefix) => path.startsWith(prefix))) continue;
    if (rule.exts && !rule.exts.includes(suffix)) continue;
    if (rule.scope === 'all' || (rule.scope === 'text' && !source)) {
      result = rule.apply(result);
    } else if (source) {
      result = segments(result, RUST.includes(suffix))
        .map(([kind, piece]) => (kind === rule.scope ? rule.apply(piece) : piece))
        .join('');
    }
  }
  return restore(result, saved);
}

function main(argv) {
  if (argv.length === 0 || argv.includes('--list')) {
    for (const name of Object.keys(STEPS)) console.log(name);
    return 0;
  }
  const step = argv[0];
  const dry = argv.includes('--dry-run');
  if (!(step in STEPS)) {
    console.error(`rename: unknown step ${step}; known: ${Object.keys(STEPS).join(', ')}`);
    return 2;
  }
  const rules = compileRules(STEPS[step]);
  for (const [from, to] of MOVES[step] ?? []) {
    console.log(`move ${from} -> ${to}`);
    const exists = existsSync(join(ROOT, from)) || (() => { try { return lstatSync(join(ROOT, from)).isSymbolicLink(); } catch { return false; } })();
    if (!dry && exists) {
      mkdirSync(dirname(join(ROOT, to)), { recursive: true });
      execFileSync('git', ['mv', from, to], { cwd: ROOT });
    }
  }
  let changed = 0;
  for (const path of trackedFiles()) {
    if (skipped(path)) continue;
    const target = join(ROOT, path);
    const text = readText(target);
    if (text === null) continue;
    const next = applyRules(text, path, rules);
    if (next !== text) {
      changed += 1;
      console.log(`rewrite ${path}`);
      if (!dry) writeFileSync(target, next);
    }
  }
  console.log(`${changed} files ${dry ? 'would change' : 'changed'}`);
  return 0;
}

process.exit(main(process.argv.slice(2)));
