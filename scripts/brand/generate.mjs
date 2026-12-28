#!/usr/bin/env node
// Write the files that cannot read brand.toml while they run, from brand.toml.
//
// Usage: node scripts/brand/generate.mjs [--check]
//
// Without an option it writes the files. With --check it writes nothing and exits 1 when a
// file differs from what the definition produces, or when a folder holds a stale copy under
// an earlier name. CI runs --check.
//
// The files are:
// - the plugin (manifests, hooks, Skills, and the scripts that download and run the
//   program), its two marketplace catalogs, and the Skill links
//   under .claude/skills, from the templates in scripts/brand/templates (`@@key@@` stands for
//   a value of brand.toml). The plugin's version is written in its templates: it is not
//   the Cargo version, and it changes only when the plugin does;
// - the package and binary names and the repository links in Cargo.toml;
// - web/src/shared/brand.generated.ts, which the web code reads;
// - docs/.vitepress/repo.ts, which the documentation site reads.
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  readlinkSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join } from 'node:path';
import { ROOT, loadBrand, render } from './brand-lib.mjs';

const TEMPLATES = join(ROOT, 'scripts', 'brand', 'templates');

// [template under scripts/brand/templates, output path]; both may hold @@key@@.
const FILES = [
  ['plugin/.claude-plugin/plugin.json', 'plugins/@@plugin@@/.claude-plugin/plugin.json'],
  ['plugin/.codex-plugin/plugin.json', 'plugins/@@plugin@@/.codex-plugin/plugin.json'],
  ['plugin/hooks/claude.json', 'plugins/@@plugin@@/hooks/claude.json'],
  ['plugin/hooks/codex.json', 'plugins/@@plugin@@/hooks/codex.json'],
  ['plugin/skills/@@skill@@/SKILL.md', 'plugins/@@plugin@@/skills/@@skill@@/SKILL.md'],
  ['plugin/skills/remote/SKILL.md', 'plugins/@@plugin@@/skills/remote/SKILL.md'],
  ['plugin/skills/return/SKILL.md', 'plugins/@@plugin@@/skills/return/SKILL.md'],
  ['plugin/skills/reverse-spec/SKILL.md', 'plugins/@@plugin@@/skills/reverse-spec/SKILL.md'],
  ['plugin/skills/board/SKILL.md', 'plugins/@@plugin@@/skills/board/SKILL.md'],
  ['plugin/scripts/@@command@@', 'plugins/@@plugin@@/scripts/@@command@@'],
  ['plugin/scripts/@@command@@.ps1', 'plugins/@@plugin@@/scripts/@@command@@.ps1'],
  ['plugin/scripts/lib.sh', 'plugins/@@plugin@@/scripts/lib.sh'],
  ['plugin/scripts/session-start', 'plugins/@@plugin@@/scripts/session-start'],
  ['claude-marketplace.json', '.claude-plugin/marketplace.json'],
  ['codex-marketplace.json', '.agents/plugins/marketplace.json'],
  ['docs-repo.ts', 'docs/.vitepress/repo.ts'],
];

// Skills of the plugin that the repository's own agents also use, as links.
const LINKED_SKILLS = ['@@skill@@', 'remote'];

const WEB_MODULE = 'web/src/shared/brand.generated.ts';

function webModule(brand) {
  const quote = (value) => `'${value.replaceAll('\\', '\\\\').replaceAll("'", "\\'")}'`;
  const fields = [
    ['name', 'name'],
    ['shortName', 'short_name'],
    ['command', 'command'],
    ['id', 'id'],
    ['envPrefix', 'env_prefix'],
    ['headerPrefix', 'header_prefix'],
    ['repository', 'repository'],
  ];
  const lines = ['// Generated from brand.toml by scripts/brand/generate.mjs. Do not edit.'];
  lines.push('export const BRAND = {');
  for (const [field, key] of fields) lines.push(`  ${field}: ${quote(brand[key])},`);
  lines.push('} as const;');
  return `${lines.join('\n')}\n`;
}

/** Cargo.toml with the package and binary names and the repository links. */
function cargoManifest(text, brand) {
  const link = `https://github.com/${brand.repository}`;
  return text
    .replace(/^name = ".*"$/m, () => `name = "${brand.crate}"`)
    .replace(/^repository = ".*"$/m, () => `repository = "${link}"`)
    .replace(/^homepage = ".*"$/m, () => `homepage = "${link}"`)
    .replace(/(\[\[bin\]\]\nname = )".*"/, (_, head) => `${head}"${brand.command}"`);
}

/** Output path to its expected text. */
function expectedFiles(brand) {
  const out = new Map();
  for (const [template, target] of FILES) {
    const text = readFileSync(join(TEMPLATES, template), 'utf8');
    out.set(render(target, brand), render(text, brand));
  }
  out.set(WEB_MODULE, webModule(brand));
  out.set('Cargo.toml', cargoManifest(readFileSync(join(ROOT, 'Cargo.toml'), 'utf8'), brand));
  return out;
}

/** Link path to its target. */
function expectedLinks(brand) {
  const links = new Map();
  for (const skill of LINKED_SKILLS) {
    const name = render(skill, brand);
    links.set(`.claude/skills/${name}`, `../../plugins/${brand.plugin}/skills/${name}`);
  }
  return links;
}

/** Folders and links an earlier brand left behind. */
function stalePaths(brand) {
  const stale = [];
  const plugins = join(ROOT, 'plugins');
  if (existsSync(plugins)) {
    for (const entry of readdirSync(plugins).sort()) {
      if (entry !== brand.plugin && !entry.startsWith('.')) stale.push(`plugins/${entry}`);
    }
  }
  const links = expectedLinks(brand);
  const skills = join(ROOT, '.claude', 'skills');
  if (existsSync(skills)) {
    for (const entry of readdirSync(skills).sort()) {
      if (!links.has(`.claude/skills/${entry}`)) stale.push(`.claude/skills/${entry}`);
    }
  }
  return stale;
}

function currentLink(path) {
  try {
    return lstatSync(path).isSymbolicLink() ? readlinkSync(path) : null;
  } catch {
    return null;
  }
}

function main(argv) {
  const check = argv.includes('--check');
  const brand = loadBrand();
  const problems = [];
  for (const [path, text] of expectedFiles(brand)) {
    const target = join(ROOT, path);
    const current = existsSync(target) ? readFileSync(target, 'utf8') : null;
    if (current === text) continue;
    problems.push(path);
    if (!check) {
      mkdirSync(dirname(target), { recursive: true });
      writeFileSync(target, text);
    }
  }
  for (const [path, destination] of expectedLinks(brand)) {
    const link = join(ROOT, path);
    if (currentLink(link) === destination) continue;
    problems.push(path);
    if (!check) {
      mkdirSync(dirname(link), { recursive: true });
      rmSync(link, { force: true, recursive: true });
      symlinkSync(destination, link);
    }
  }
  const stale = stalePaths(brand);
  if (check) {
    for (const path of problems) console.error(`generate: ${path} does not match brand.toml`);
    for (const path of stale) console.error(`generate: ${path} belongs to an earlier brand`);
    if (problems.length > 0 || stale.length > 0) {
      console.error(
        'Run `node scripts/brand/generate.mjs` and move or remove stale paths.',
      );
      return 1;
    }
    return 0;
  }
  for (const path of problems) console.log(`wrote ${path}`);
  for (const path of stale) {
    console.log(`stale: ${path} belongs to an earlier brand; move it with \`git mv\` or remove it`);
  }
  return 0;
}

process.exit(main(process.argv.slice(2)));
