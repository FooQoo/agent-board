import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '@playwright/test';
import { allPages, devFiles, guideFiles, guideScreenshots, readRepoFile, repoRoot } from './site';
import { siteBase } from '../site-base';

// Static checks that need no browser: the Pages workflow, links to the removed documents,
// the contributor instructions, and the source files behind the pages.

// Split the workflow into its top-level sections ("on", "permissions", "jobs", ...) and jobs.
function workflowParts(text: string) {
  const sections: Record<string, string> = {};
  let current = '';
  for (const line of text.split('\n')) {
    const key = /^([a-z-]+):/.exec(line);
    if (key) current = key[1];
    sections[current] = (sections[current] ?? '') + line + '\n';
  }
  const jobs: Record<string, string> = {};
  let job = '';
  for (const line of (sections.jobs ?? '').split('\n')) {
    const key = /^ {2}([a-z-]+):\s*$/.exec(line);
    if (key) job = key[1];
    if (job) jobs[job] = (jobs[job] ?? '') + line + '\n';
  }
  return { sections, jobs };
}

test.describe('Pages workflow (AC-9)', () => {
  const text = readRepoFile('.github', 'workflows', 'docs.yml');
  const { sections, jobs } = workflowParts(text);
  // The demo is built from web/ and tested by e2e/demo/, so a change to either rebuilds the site as well.
  const paths = [
    '"docs/**"',
    '"web/**"',
    '"e2e/demo/**"',
    '"e2e/playwright.demo.config.ts"',
    '"e2e/docs/**"',
    '"e2e/playwright.docs.config.ts"',
    '".github/workflows/docs.yml"',
  ];

  test('runs on pull requests and pushes to main that touch docs, the web UI, or the demo suite, and on demand', () => {
    const on = sections.on;
    const pullRequest = /pull_request:\n([\s\S]*?)\n {2}(?:push|workflow_dispatch):/.exec(on)?.[1] ?? '';
    const push = /push:\n([\s\S]*?)\n {2}workflow_dispatch:/.exec(on)?.[1] ?? '';
    for (const p of paths) {
      expect(pullRequest).toContain(p);
      expect(push).toContain(p);
    }
    expect(pullRequest).not.toContain('branches');
    expect(push).toMatch(/branches: \[main\]/);
    expect(on).toContain('workflow_dispatch:');
  });

  test('keeps the default permission read-only and serializes runs in the pages group', () => {
    expect(sections.permissions).toMatch(/contents: read/);
    expect(sections.permissions).not.toMatch(/pages: write|id-token: write/);
    expect(sections.concurrency).toMatch(/group: pages/);
  });

  test('build job builds the site and the demo, and uploads the artifact outside pull requests', () => {
    expect(Object.keys(jobs).sort()).toEqual(['build', 'deploy']);
    const build = jobs.build;
    expect(build).toContain('pnpm --dir docs install --frozen-lockfile');
    expect(build).toContain('pnpm --dir web install --frozen-lockfile');
    expect(build).toContain('pnpm --dir docs build');
    // Node and pnpm are pinned once, as in ci.yml.
    expect(sections.env).toMatch(/NODE_VERSION: "24"/);
    expect(sections.env).toMatch(/PNPM_VERSION: "12"/);
    expect(build).toContain('version: ${{ env.PNPM_VERSION }}');
    expect(build).toContain('node-version: ${{ env.NODE_VERSION }}');
    expect(build).toMatch(
      /cache-dependency-path: \|\n\s+docs\/pnpm-lock\.yaml\n\s+web\/pnpm-lock\.yaml\n\s+e2e\/pnpm-lock\.yaml/,
    );
    expect(build).not.toMatch(/cargo|rustup/);
    // VitePress empties its output folder, so the demo goes in after the site build.
    const siteBuild = build.indexOf('pnpm --dir docs build');
    const demoBuild = build.indexOf('pnpm --dir web build:demo');
    const copy = build.indexOf('cp -R web/dist-demo docs/.vitepress/dist/demo');
    expect(siteBuild).toBeGreaterThan(-1);
    expect(demoBuild).toBeGreaterThan(siteBuild);
    expect(copy).toBeGreaterThan(demoBuild);
    expect(copy).toBeLessThan(build.indexOf('actions/upload-pages-artifact'));
    // The demo suite tests the copied demo on every run, pull requests included, so a broken demo
    // stops the job before Pages is configured or anything is uploaded.
    const e2eInstall = build.indexOf('pnpm --dir e2e install --frozen-lockfile');
    const browser = build.indexOf('pnpm --dir e2e exec playwright install --with-deps chromium');
    const demoTest = build.indexOf('pnpm --dir e2e test:demo');
    expect(e2eInstall).toBeGreaterThan(-1);
    expect(e2eInstall).toBeLessThan(demoTest);
    expect(browser).toBeGreaterThan(copy);
    expect(demoTest).toBeGreaterThan(browser);
    expect(demoTest).toBeLessThan(build.indexOf('actions/configure-pages'));
    expect(demoTest).toBeLessThan(build.indexOf('actions/upload-pages-artifact'));
    // No `if:` on the step: the next line starts the next step.
    expect(build).toMatch(/- name: Test the demo\n\s+run: pnpm --dir e2e test:demo\n\s+- /);
    // The site suite runs on the finished site, demo included, before the demo suite, and keeps its
    // results when it fails.
    const siteTest = build.indexOf('pnpm --dir e2e test:docs');
    expect(siteTest).toBeGreaterThan(browser);
    expect(siteTest).toBeLessThan(demoTest);
    expect(build).toMatch(/- name: Test the documentation site\n\s+run: pnpm --dir e2e test:docs\n\s+- /);
    expect(build).toContain('agent-board-docs-e2e-results');
    expect(build).not.toMatch(/pages: write|id-token: write/);
    // Upload and Pages configuration are skipped on pull requests.
    for (const action of ['actions/configure-pages', 'actions/upload-pages-artifact']) {
      const step = new RegExp(`uses: ${action}@[0-9a-f]{40}[^\\n]*\\n\\s+if: github.event_name != 'pull_request'`);
      expect(build).toMatch(step);
    }
    expect(build).toContain('path: docs/.vitepress/dist');
  });

  test('pins every action to a full commit SHA', () => {
    const uses = [...text.matchAll(/uses: (\S+)/g)].map((m) => m[1]);
    expect(uses.length).toBeGreaterThan(0);
    for (const action of uses) expect(action).toMatch(/^[\w.-]+\/[\w.-]+@[0-9a-f]{40}$/);
  });

  test('deploy job runs only off pull requests, after the build, with the Pages permissions', () => {
    const deploy = jobs.deploy;
    expect(deploy).toContain("if: github.event_name != 'pull_request'");
    expect(deploy).toMatch(/needs: build/);
    expect(deploy).toMatch(/pages: write/);
    expect(deploy).toMatch(/id-token: write/);
    // The deploy job runs without the github-pages environment.
    expect(deploy).not.toMatch(/environment:/);
    expect(deploy).toMatch(/uses: actions\/deploy-pages@/);
  });
});

test.describe('removed documents (AC-10)', () => {
  test('the old usage and mobile monitor sources are gone', () => {
    for (const name of ['usage.md', 'mobile-monitor.md']) {
      expect(fs.existsSync(path.join(repoRoot, 'docs', name)), `docs/${name}`).toBe(false);
    }
  });

  test('nothing in the repository links to them', () => {
    const patterns = ['docs/usage.md', 'docs/mobile-monitor.md', '](usage.md', '](mobile-monitor.md', '](./usage.md', '](./mobile-monitor.md', '](../usage.md', '](../mobile-monitor.md'];
    for (const pattern of patterns) {
      let out = '';
      try {
        out = execFileSync(
          'git',
          ['grep', '-nF', pattern, '--', '.', ':(exclude)e2e/docs'],
          { cwd: repoRoot, encoding: 'utf8' },
        );
      } catch (error) {
        // git grep exits 1 when nothing matches.
        if ((error as { status?: number }).status !== 1) throw error;
      }
      expect(out, `references to ${pattern}`).toBe('');
    }
  });

  test('the READMEs link to the site', () => {
    const site = 'https://fooqoo.github.io/agent-board/';
    for (const file of ['README.md', 'README.ja.md']) {
      expect(readRepoFile(file), file).toContain(site);
    }
    expect(readRepoFile('README.ja.md')).toContain(`${site}ja/guide/`);
  });
});

test.describe('contributor instructions (AC-10)', () => {
  test('AGENTS.md indexes the developer reference, the guide, and the contributor guide', () => {
    const agents = readRepoFile('AGENTS.md');
    for (const target of [
      'docs/dev/index.md',
      'docs/dev/concepts/overview.md',
      'docs/dev/concepts/tasks-and-states.md',
      'docs/dev/concepts/saving-and-recovery.md',
      'docs/dev/concepts/agents.md',
      'docs/dev/concepts/security.md',
      'docs/dev/reference/files.md',
      'docs/dev/reference/web-api.md',
      'docs/dev/reference/errors.md',
      'docs/dev/troubleshooting.md',
      'docs/dev/getting-started/setup.md',
      'docs/dev/getting-started/pull-request.md#conventions',
      'docs/dev/getting-started/pull-request.md#verification',
      'docs/dev/docs-and-images.md',
      'docs/guide/reference/cli.md',
    ]) {
      expect(agents, target).toContain(`](${target})`);
    }
  });

  for (const dir of [path.join('docs', 'dev'), path.join('docs', 'ja', 'dev')]) {
    test(`${dir} describes build, preview, screenshots, videos, the workflow, and the language rule`, () => {
      const text = ['getting-started/setup.md', 'getting-started/pull-request.md', 'docs-and-images.md']
        .map((file) => readRepoFile(dir, file))
        .join('\n');
      for (const command of [
        'pnpm --dir docs install',
        'pnpm --dir docs dev',
        'pnpm --dir docs build',
        'pnpm --dir docs preview',
        'node e2e/scripts/docs-screenshots.mjs',
        'node e2e/scripts/demo-video.mjs',
        '.github/workflows/docs.yml',
        'docs/ja/',
        'docs/ja/**',
        'CONTRIBUTING.ja.md',
      ]) {
        expect(text, command).toContain(command);
      }
    });
  }

  for (const [file, site] of [
    ['CONTRIBUTING.md', 'https://fooqoo.github.io/agent-board/dev/getting-started/setup'],
    ['CONTRIBUTING.ja.md', 'https://fooqoo.github.io/agent-board/ja/dev/getting-started/setup'],
  ]) {
    test(`${file} points to the contributor guide on the site`, () => {
      expect(readRepoFile(file)).toContain(site);
    });
  }
});

test.describe('site sources', () => {
  test('both languages have the same pages with the same number of sections', () => {
    for (const file of guideFiles) {
      const en = readRepoFile('docs', 'guide', `${file}.md`);
      const ja = readRepoFile('docs', 'ja', 'guide', `${file}.md`);
      const sections = (text: string) => text.split('\n').filter((line) => /^## /.test(line)).length;
      expect(sections(ja), `${file}: ## headings`).toBe(sections(en));
      expect(en).not.toContain('docs-site:placeholder');
      expect(ja).not.toContain('docs-site:placeholder');
    }
    for (const file of devFiles) {
      const en = readRepoFile('docs', 'dev', `${file}.md`);
      const ja = readRepoFile('docs', 'ja', 'dev', `${file}.md`);
      const sections = (text: string) => text.split('\n').filter((line) => /^##+ /.test(line)).length;
      expect(sections(ja), `dev/${file}: headings`).toBe(sections(en));
    }
  });

  test('every guide and developer page on disk is in the sidebar, in both languages', () => {
    const onDisk = (...dir: string[]) => {
      const root = path.join(repoRoot, ...dir);
      return (fs.readdirSync(root, { recursive: true }) as string[])
        .filter((name) => name.endsWith('.md'))
        .map((name) => name.slice(0, -3).split(path.sep).join('/'))
        .sort();
    };
    for (const [chapter, files] of [['guide', guideFiles], ['dev', devFiles]] as const) {
      expect(onDisk('docs', chapter), `docs/${chapter}`).toEqual([...files].sort());
      expect(onDisk('docs', 'ja', chapter), `docs/ja/${chapter}`).toEqual([...files].sort());
    }
    expect(allPages).toHaveLength(2 * (1 + guideFiles.length + devFiles.length));
  });

  test('the guide screenshots exist as readable PNGs, each in English and Japanese', () => {
    const png = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    for (const name of Object.keys(guideScreenshots)) {
      for (const suffix of ['.png', '.ja.png']) {
        const file = path.join(repoRoot, 'docs', 'images', 'guide', `${name}${suffix}`);
        const data = fs.readFileSync(file);
        expect(data.subarray(0, 8).equals(png), `${name}${suffix} is a PNG`).toBe(true);
        expect(data.readUInt32BE(16), `${name}${suffix} width`).toBeGreaterThan(0);
        expect(data.readUInt32BE(20), `${name}${suffix} height`).toBeGreaterThan(0);
      }
    }
    // No screenshot exists in one language only.
    const files = fs.readdirSync(path.join(repoRoot, 'docs', 'images', 'guide')).filter((f) => f.endsWith('.png'));
    const english = files.filter((f) => !f.endsWith('.ja.png')).map((f) => f.replace(/\.png$/, '')).sort();
    const japanese = files.filter((f) => f.endsWith('.ja.png')).map((f) => f.replace(/\.ja\.png$/, '')).sort();
    expect(japanese).toEqual(english);
    for (const name of Object.keys(guideScreenshots)) expect(english).toContain(name);
  });

  test('demo videos and posters are committed and the videos are small enough', () => {
    for (const name of ['demo.mp4', 'demo.ja.mp4', 'demo.jpg', 'demo.ja.jpg']) {
      const file = path.join(repoRoot, 'docs', 'public', 'videos', name);
      expect(fs.statSync(file).size, name).toBeGreaterThan(0);
      if (name.endsWith('.mp4')) expect(fs.statSync(file).size, name).toBeLessThanOrEqual(6 * 1024 * 1024);
    }
  });

  test('every old guide URL has a redirect page that points at an existing page', () => {
    const dist = path.join(repoRoot, 'docs', '.vitepress', 'dist');
    const source = readRepoFile('docs', '.vitepress', 'redirects.ts');
    const pairs = [...source.matchAll(/\['(guide\/[^']+)', '(guide\/[^']+)'\]/g)].map((m) => [m[1], m[2]]);
    expect(pairs).toHaveLength(11);
    for (const [from, to] of pairs.flatMap(([f, t]) => [[f, t], [`ja/${f}`, `ja/${t}`]])) {
      const html = fs.readFileSync(path.join(dist, `${from}.html`), 'utf8');
      expect(html, from).toContain(`<link rel="canonical" href="${siteBase}${to}">`);
      expect(html, from).toContain(`http-equiv="refresh" content="0; url=${siteBase}${to}"`);
      expect(html, from).toContain(`<a href="${siteBase}${to}">`);
      expect(fs.existsSync(path.join(dist, `${to}.html`)), to).toBe(true);
    }
  });

  test('build output and cache are ignored by Git', () => {
    const ignore = readRepoFile('.gitignore');
    expect(ignore).toContain('docs/.vitepress/dist/');
    expect(ignore).toContain('docs/.vitepress/cache/');
  });
});
