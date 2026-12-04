import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export type Lang = 'en' | 'ja';

// The sidebars come from docs/.vitepress/config.ts, so a page added or removed there is
// followed here without editing a list. Each group's pages are read in order, in the
// guideGroups and devGroups declarations.
function sidebarGroups(name: string, next: string): string[][] {
  const config = fs.readFileSync(path.join(repoRoot, 'docs', '.vitepress', 'config.ts'), 'utf8');
  const start = config.indexOf(`const ${name}: Group[]`);
  const end = config.indexOf(next, start);
  if (start < 0 || end < 0) throw new Error(`docs/.vitepress/config.ts no longer declares ${name}`);
  return config
    .slice(start, end)
    .split(/^ {2}\{\n {4}en:/m)
    .slice(1)
    .map((group) => [...group.matchAll(/file: '([^']+)'/g)].map((m) => m[1]));
}

export const guideGroupFiles = sidebarGroups('guideGroups', 'const devGroups');
export const devGroupFiles = sidebarGroups('devGroups', 'function pageLink');

// Sidebar order of the guide and of the developer chapter.
export const guideFiles: string[] = guideGroupFiles.flat();
export const devFiles: string[] = devGroupFiles.flat();

export type GuideFile = string;
export type DevFile = string;
export type PageFile = GuideFile | 'home';

export function pagePath(lang: Lang, file: PageFile): string {
  const prefix = lang === 'ja' ? 'ja/' : '';
  if (file === 'home') return prefix;
  return file === 'index' ? `${prefix}guide/` : `${prefix}guide/${file}`;
}

export function devPagePath(lang: Lang, file: DevFile): string {
  const prefix = lang === 'ja' ? 'ja/' : '';
  return file === 'index' ? `${prefix}dev/` : `${prefix}dev/${file}`;
}

// Every page of the site in both languages: the home page, the guide pages, and the developer pages.
export const allPages: { lang: Lang; file: string; path: string }[] = (['en', 'ja'] as Lang[]).flatMap((lang) => [
  ...(['home', ...guideFiles] as PageFile[]).map((file) => ({ lang, file, path: pagePath(lang, file) })),
  ...devFiles.map((file) => ({ lang, file: `dev/${file}`, path: devPagePath(lang, file) })),
]);

// Pages that must render a Mermaid diagram.
export const mermaidFiles: PageFile[] = ['index', 'delegate/decisions', 'delegate/agents'];

// The guide screenshots covered by the page-level language checks (each also has a Japanese file)
// and the guide page that shows each one.
export const guideScreenshots: Record<string, GuideFile> = {
  'card-detail': 'watch/board',
  archive: 'watch/board',
  settings: 'watch/board',
  'board-dark': 'watch/board',
  question: 'delegate/decisions',
  editor: 'watch/editing',
  'ask-ai': 'watch/editing',
  docs: 'watch/docs',
};

export function screenshotFile(name: string, lang: Lang): string {
  return lang === 'ja' ? `${name}.ja.png` : `${name}.png`;
}

// Vite bundles an image as /assets/<name>[.ja].<hash>.png; match exactly one language's file.
export function assetPattern(name: string, lang: Lang): RegExp {
  return new RegExp(`/assets/${name}\\.${lang === 'ja' ? 'ja\\.' : ''}[\\w-]+\\.png$`);
}

export function readRepoFile(...segments: string[]): string {
  return fs.readFileSync(path.join(repoRoot, ...segments), 'utf8');
}
