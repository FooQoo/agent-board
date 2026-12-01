import { expect, test, type Page } from '@playwright/test';
import {
  allPages,
  assetPattern,
  devFiles,
  devPagePath,
  guideFiles,
  guideScreenshots,
  mermaidFiles,
  pagePath,
  screenshotFile,
  type Lang,
} from './site';
import { siteBase } from '../site-base';

const langs: Lang[] = ['en', 'ja'];
// The landing links come from the frontmatter of docs/index.md, so they do not follow the repository name.
const repoUrl = 'https://github.com/FooQoo/remote-agent-project';

// Markdown syntax must not leak into rendered prose. Code samples may intentionally contain it.
async function unparsedStrongMarkers(page: Page): Promise<string[]> {
  return page.locator('.vp-doc').evaluateAll((roots) => {
    const markers: string[] = [];
    for (const root of roots) {
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const node = walker.currentNode;
        if (node.parentElement?.closest('pre, code, script, style')) continue;
        if (node.textContent?.includes('**')) markers.push(node.textContent);
      }
    }
    return markers;
  });
}

// A diagram that fits the page can still be unreadable when its labels are scaled down.
async function expectReadableDiagrams(page: Page) {
  for (const diagram of await page.locator('.mermaid').all()) {
    const svg = diagram.locator('svg');
    await expect(svg).toBeVisible();
    const readLabels = () => svg.evaluate((element: SVGSVGElement) => {
      const scale = element.getBoundingClientRect().width / element.viewBox.baseVal.width;
      return Array.from(element.querySelectorAll('.nodeLabel, .edgeLabel, text'))
        .filter((label) => label.textContent?.trim())
        .map((label) => ({
          text: label.textContent,
          size: parseFloat(getComputedStyle(label).fontSize) * scale,
        }));
    });
    // Mermaid replaces its initial SVG asynchronously, including during theme changes.
    await expect.poll(async () => {
      const labels = await readLabels();
      return labels.length > 0 && labels.every((label) => Number.isFinite(label.size) && label.size >= 12);
    }, { message: 'diagram labels render at a readable size' }).toBe(true);
  }
}

// Scroll every rendered image into view (so lazy images load) and report the ones that failed
// to decode. Images that are not rendered (the logo of the other color scheme) are skipped.
async function brokenImages(page: Page): Promise<string[]> {
  return page.evaluate(async () => {
    const broken: string[] = [];
    for (const img of Array.from(document.images)) {
      if (img.getClientRects().length === 0) continue;
      img.scrollIntoView({ block: 'center' });
      if (!img.complete) {
        await new Promise<void>((resolve) => {
          img.addEventListener('load', () => resolve(), { once: true });
          img.addEventListener('error', () => resolve(), { once: true });
        });
      }
      if (img.naturalWidth === 0) broken.push(img.getAttribute('src') ?? '(no src)');
    }
    return broken;
  });
}

// AC-2: the home page leads with the message, the install command, and two buttons, then the loop and features
for (const lang of langs) {
  const en = lang === 'en';
  test(`home page (${lang}) shows the hero, the install command, the loop, and the features`, async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write']);
    const response = await page.goto(pagePath(lang, 'home'));
    expect(response?.status()).toBe(200);

    const landing = page.locator('.landing');
    await expect(landing.locator('h1')).toHaveCount(1);
    await expect(landing.locator('h1')).toHaveText(
      en ? /^Big work moves on\s*without you driving it\.$/ : /^人が回さなくても、\s*大きな仕事が進む。$/,
    );

    // The install command is shown and copied as plain text.
    const hero = landing.locator('.lp-hero');
    await expect(hero.locator('.lp-command code')).toHaveText('$ brew install fooqoo/tap/agboard');
    const copy = hero.getByRole('button', { name: en ? 'Copy command' : 'コマンドをコピー' });
    await copy.click();
    await expect(hero.getByRole('button', { name: en ? 'Copied' : 'コピーしました' })).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('brew install fooqoo/tap/agboard');

    const start = hero.getByRole('link', { name: en ? 'Get started' : 'はじめる' });
    await expect(start).toHaveAttribute('href', en ? `${siteBase}guide/getting-started` : `${siteBase}ja/guide/getting-started`);
    await expect(hero.getByRole('link', { name: 'GitHub' })).toHaveAttribute('href', repoUrl);

    // Four project-management abilities, then a loop of six steps across four lanes: the request,
    // the approval of the start, and the answers on the way are the user's.
    await expect(landing.locator('.lp-questions--four li')).toHaveCount(4);
    await expect(landing.locator('.lp-loop__lane')).toHaveCount(4);
    await expect(landing.locator('.lp-loop .lp-card')).toHaveCount(6);
    await expect(landing.locator('.lp-loop .lp-card--human')).toHaveCount(3);

    // Four features; only Docs carries the public preview badge.
    await expect(landing.locator('.lp-feature')).toHaveCount(4);
    const badges = landing.getByRole('link', { name: en ? 'Public preview' : 'パブリックプレビュー' });
    const stages = `${siteBase}${pagePath(lang, 'feature-stages')}`;
    expect(await badges.evaluateAll((els) => els.map((el) => el.getAttribute('href')))).toEqual([
      `${stages}#docs`,
    ]);

    const boardSrc = (await docImageSources(page)).find((src) => assetPattern('board', lang).test(src));
    expect(boardSrc).toBeTruthy();
    await expect(landing.locator(`.lp-feature img[src="${boardSrc}"]`)).toHaveClass(/screenshot/);
    expect(await brokenImages(page)).toEqual([]);

    // The start button opens a real page.
    await start.click();
    await expect(page.locator('h1').first()).toBeVisible();
  });

  // The page's links come from its frontmatter, outside VitePress's dead-link check.
  test(`every link on the ${lang} home page opens a page and its section`, async ({ page, request }) => {
    await page.goto(pagePath(lang, 'home'));
    const hrefs = await page.locator('.landing a').evaluateAll((els) => els.map((el) => el.getAttribute('href') ?? ''));
    const internal = [...new Set(hrefs.filter((href) => href.startsWith(siteBase)))];
    // The guide pages the sections link to: the steps, features, stages, and agents.
    expect(internal.length).toBeGreaterThanOrEqual(8);
    for (const href of internal) {
      const [url, hash] = href.split('#');
      const res = await request.get(url.replace(siteBase, ''));
      expect(res.status(), href).toBe(200);
      if (hash) expect(await res.text(), href).toContain(`id="${hash}"`);
    }
    // Outside the site: GitHub twice, and the official page of each supported agent.
    expect(hrefs.filter((href) => !href.startsWith(siteBase))).toEqual([
      repoUrl,
      'https://www.claude.com/product/claude-code',
      'https://developers.openai.com/codex',
      repoUrl,
    ]);
    // The agents are names with links, opened in a new tab; no company logo is shown.
    const agents = page.locator('.lp-agents a');
    await expect(agents).toHaveCount(2);
    for (const agent of await agents.all()) {
      await expect(agent).toHaveAttribute('target', '_blank');
      await expect(agent).toHaveAttribute('rel', 'noopener noreferrer');
    }
    await expect(page.locator('.lp-agents img')).toHaveCount(0);
    await expect(page.locator('.lp-agents__trademark')).toContainText(lang === 'en' ? 'not affiliated' : '提携しておらず');
  });
}

// AC-1, AC-3: all guide and developer pages open, have an h1, no placeholder, images load, sidebar matches
for (const { lang, file, path: urlPath } of allPages.filter((p) => p.file !== 'home')) {
  test(`page ${urlPath} renders content and loads its images`, async ({ page }) => {
    const response = await page.goto(urlPath);
    expect(response?.status()).toBe(200);
    expect(await response?.text()).not.toContain('docs-site:placeholder');
    await expect(page.locator('.vp-doc h1')).toHaveCount(1);
    await expect(page.locator('.vp-doc h1')).not.toBeEmpty();
    expect(await brokenImages(page)).toEqual([]);

    expect(await unparsedStrongMarkers(page)).toEqual([]);

    // The current page is highlighted in the sidebar.
    const active = page.locator('.VPSidebarItem.is-active > .item a').first();
    await expect(active).toHaveAttribute('href', `${siteBase}${urlPath}`);
    expect(file).toBeTruthy();
  });
}

test('the sidebar lists the seventeen guide pages in five groups, in the same order in both languages', async ({ page }) => {
  const hrefs: Record<Lang, string[]> = { en: [], ja: [] };
  for (const lang of langs) {
    await page.goto(pagePath(lang, 'index'));
    await expect(page.locator('.VPSidebar .VPSidebarItem.level-0')).toHaveCount(5);
    const links = page.locator('.VPSidebar .VPSidebarItem.level-1 > .item a.link');
    await expect(links).toHaveCount(guideFiles.length);
    hrefs[lang] = await links.evaluateAll((els) => els.map((el) => el.getAttribute('href') ?? ''));
  }
  expect(hrefs.en).toEqual(guideFiles.map((f) => `${siteBase}${pagePath('en', f)}`));
  expect(hrefs.ja).toEqual(guideFiles.map((f) => `${siteBase}${pagePath('ja', f)}`));
  // Same order: stripping the language prefix gives identical lists.
  expect(hrefs.ja.map((h) => h.replace(`${siteBase}ja/`, siteBase))).toEqual(hrefs.en);
});

test('the developer chapter is in the nav and its sidebar lists twenty-three pages in four groups', async ({ page }) => {
  for (const lang of langs) {
    await page.goto(pagePath(lang, 'home'));
    const nav = page.locator('.VPNavBarMenu').getByRole('link', { name: lang === 'en' ? 'Developers' : '開発者向け' });
    await expect(nav).toHaveAttribute('href', `${siteBase}${devPagePath(lang, 'index')}`);
    await page.goto(devPagePath(lang, 'index'));
    await expect(page.locator('.VPSidebar .VPSidebarItem.level-0')).toHaveCount(4);
    const links = page.locator('.VPSidebar .VPSidebarItem.level-1 > .item a.link');
    expect(await links.evaluateAll((els) => els.map((el) => el.getAttribute('href') ?? ''))).toEqual(
      devFiles.map((f) => `${siteBase}${devPagePath(lang, f)}`),
    );
  }
});

// AC-4: language switch
for (const file of guideFiles) {
  test(`language menu moves between the English and Japanese ${file} page`, async ({ page }) => {
    await page.goto(pagePath('en', file));
    const menu = page.locator('.VPNavBarTranslations');
    await menu.getByRole('button', { name: 'Change language' }).click();
    await menu.getByRole('link', { name: '日本語' }).click();
    await expect(page).toHaveURL(new RegExp(`${siteBase}${pagePath('ja', file).replace('/', '\\/')}$`));
    await expect(page.locator('html')).toHaveAttribute('lang', 'ja');
    expect(await brokenImages(page)).toEqual([]);
    for (const src of await docImageSources(page)) expect(src).toMatch(/\.ja\.[\w-]+\.png$/);

    await page.locator('.VPNavBarTranslations').getByRole('button', { name: '言語を変更' }).click();
    await page.locator('.VPNavBarTranslations').getByRole('link', { name: 'English' }).click();
    await expect(page).toHaveURL(new RegExp(`${siteBase}${pagePath('en', file).replace('/', '\\/')}$`));
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    for (const src of await docImageSources(page)) expect(src).not.toMatch(/\.ja\./);
  });
}

// Source of every content image on the page, in document order. The home page draws its own sections.
async function docImageSources(page: Page): Promise<string[]> {
  return page.locator('.vp-doc img, .landing img').evaluateAll((els) => els.map((el) => el.getAttribute('src') ?? ''));
}

// AC-4, AC-5: the nine guide screenshots are shown, in the right language
test('every guide screenshot appears on its page in English and Japanese', async ({ page }) => {
  const seen = new Set<string>();
  for (const lang of langs) {
    for (const [name, file] of Object.entries(guideScreenshots)) {
      await page.goto(pagePath(lang, file));
      const sources = await docImageSources(page);
      const match = sources.filter((src) => assetPattern(name, lang).test(src));
      expect(match, `${lang} ${file} should show ${screenshotFile(name, lang)}`).toHaveLength(1);
      // The other language's file is not used on this page.
      const otherLang: Lang = lang === 'en' ? 'ja' : 'en';
      expect(sources.filter((src) => assetPattern(name, otherLang).test(src))).toHaveLength(0);

      const img = page.locator(`.vp-doc img[src="${match[0]}"]`);
      await img.scrollIntoViewIfNeeded();
      await expect(img).toBeVisible();
      await expect(img).toHaveClass(/screenshot/);
      expect(await img.evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);
      seen.add(screenshotFile(name, lang));
    }
  }
  expect(seen.size).toBe(18);
});

// AC-5: the existing board / epic / mobile images are still used
test('board, epic, and mobile screenshots appear on the home and feature pages', async ({ page }) => {
  for (const lang of langs) {
    const targets: [string, string][] = [
      [pagePath(lang, 'home'), 'board'],
      [pagePath(lang, 'home'), 'epic'],
      [pagePath(lang, 'home'), 'mobile-cards'],
      [pagePath(lang, 'home'), 'mobile-question'],
      [pagePath(lang, 'home'), 'mobile'],
      [pagePath(lang, 'home'), 'tablet'],
      [pagePath(lang, 'index'), 'board'],
      [pagePath(lang, 'watch/epics'), 'epic'],
      [pagePath(lang, 'delegate/decisions'), 'mobile-question'],
      [pagePath(lang, 'watch/remote-access'), 'mobile'],
    ];
    for (const [url, name] of targets) {
      await page.goto(url);
      const match = (await docImageSources(page)).filter((src) => assetPattern(name, lang).test(src));
      expect(match.length, `${lang} ${url} should show ${name}`).toBeGreaterThan(0);
      const img = page.locator(`img[src="${match[0]}"]`).first();
      await img.scrollIntoViewIfNeeded();
      // The landing images load lazily, so give each one a moment after it scrolls into view.
      await expect.poll(() => img.evaluate((el: HTMLImageElement) => el.naturalWidth), { message: `${lang} ${url} ${name}` }).toBeGreaterThan(0);
    }
  }
});

// AC-6: Mermaid
for (const lang of langs) {
  for (const file of mermaidFiles) {
    test(`mermaid diagram renders on the ${lang} ${file} page`, async ({ page }) => {
      await page.goto(pagePath(lang, file));
      const diagrams = page.locator('.mermaid');
      await expect(diagrams.first()).toBeVisible();
      for (const diagram of await diagrams.all()) {
        await expect(diagram.locator('svg')).toHaveCount(1);
        await expect(diagram.locator('svg')).toBeVisible();
      }
      // No unrendered source blocks are left behind.
      await expect(page.locator('.language-mermaid')).toHaveCount(0);
    });
  }
}

// AC-7: local search
const searchCases: { lang: Lang; term: string; hrefPart: string }[] = [
  { lang: 'en', term: 'epic', hrefPart: `${siteBase}guide/watch/epics` },
  { lang: 'en', term: 'archive', hrefPart: `${siteBase}guide/watch/board` },
  { lang: 'ja', term: 'エピック', hrefPart: `${siteBase}ja/guide/watch/epics` },
  { lang: 'ja', term: 'アーカイブ', hrefPart: `${siteBase}ja/guide/watch/board` },
];
for (const { lang, term, hrefPart } of searchCases) {
  test(`search (${lang}) finds "${term}"`, async ({ page }) => {
    await page.goto(pagePath(lang, 'index'));
    await page.locator('#local-search button').click();
    const input = page.locator('#localsearch-input');
    await expect(input).toBeVisible();
    await input.fill(term);
    const results = page.locator('#localsearch-list a.result');
    await expect(results.first()).toBeVisible();
    const hrefs = await results.evaluateAll((els) => els.map((el) => el.getAttribute('href') ?? ''));
    expect(hrefs.some((h) => h.startsWith(hrefPart))).toBe(true);
    // Results stay inside the current language.
    if (lang === 'en') expect(hrefs.every((h) => !h.includes('/ja/'))).toBe(true);
    else expect(hrefs.every((h) => h.includes('/ja/'))).toBe(true);
  });
}

// AC-8: dark mode and no horizontal scroll at 375px
test('the appearance switch toggles dark mode and the choice persists', async ({ page }) => {
  await page.goto(pagePath('en', 'home'));
  const html = page.locator('html');
  await expect(html).not.toHaveClass(/dark/);
  await page.getByRole('switch', { name: 'Switch to dark theme' }).click();
  await expect(html).toHaveClass(/dark/);
  await page.reload();
  await expect(html).toHaveClass(/dark/);
  await page.getByRole('switch', { name: 'Switch to light theme' }).click();
  await expect(html).not.toHaveClass(/dark/);

  await page.goto(pagePath('ja', 'home'));
  await page.getByRole('switch', { name: 'ダークモードに切り替え' }).click();
  await expect(html).toHaveClass(/dark/);
});

// Long route names must not squeeze the description column into a few characters.
for (const width of [375, 1440]) {
  for (const lang of langs) {
    for (const scheme of ['light', 'dark'] as const) {
      test(`table columns stay readable and scroll at ${width}px (${lang}, ${scheme})`, async ({ page }) => {
        await page.setViewportSize({ width, height: 900 });
        await page.addInitScript((value) => {
          localStorage.setItem('vitepress-theme-appearance', value);
        }, scheme);
        await page.goto(devPagePath(lang, 'reference/errors'));
        const table = page.locator('.vp-doc table').first();
        await expect(table).toBeVisible();
        const dimensions = await table.evaluate((el) => ({
          viewport: el.clientWidth,
          content: el.scrollWidth,
          description: el.querySelector('tbody td:nth-child(2)')!.getBoundingClientRect().width,
          page: document.documentElement.scrollWidth,
          window: window.innerWidth,
        }));
        expect(dimensions.description).toBeGreaterThanOrEqual(280);
        expect(dimensions.content).toBeGreaterThan(dimensions.viewport);
        expect(dimensions.page).toBeLessThanOrEqual(dimensions.window);
        await table.evaluate((el) => { el.scrollLeft = el.scrollWidth; });
        expect(await table.evaluate((el) => el.scrollLeft)).toBeGreaterThan(0);
      });
    }
  }
}

test.describe('375px viewport', () => {
  test.use({ viewport: { width: 375, height: 812 } });
  for (const scheme of ['light', 'dark'] as const) {
    for (const { path: urlPath } of allPages) {
      test(`${urlPath || 'home'} has no horizontal scroll (${scheme})`, async ({ page }) => {
        await page.emulateMedia({ colorScheme: scheme });
        await page.addInitScript((value) => {
          localStorage.setItem('vitepress-theme-appearance', value);
        }, scheme);
        await page.goto(urlPath);
        await expect(page.locator('html')).toHaveClass(scheme === 'dark' ? /dark/ : /^(?!.*dark)/);
        await expect(page.locator('h1').first()).toBeVisible();
        expect(await brokenImages(page)).toEqual([]);
        await expectReadableDiagrams(page);
        const overflow = await page.evaluate(() => ({
          scroll: document.documentElement.scrollWidth,
          inner: window.innerWidth,
        }));
        expect(overflow.scroll).toBeLessThanOrEqual(overflow.inner);
      });
    }
  }
});

// AC-8 at desktop width too
for (const { path: urlPath } of allPages) {
  test(`${urlPath || 'home'} has no horizontal scroll at 1440px`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(urlPath);
    await expect(page.locator('h1').first()).toBeVisible();
    await expectReadableDiagrams(page);
    const overflow = await page.evaluate(() => ({
      scroll: document.documentElement.scrollWidth,
      inner: window.innerWidth,
    }));
    expect(overflow.scroll).toBeLessThanOrEqual(overflow.inner);
  });
}

// AC-11: demo video
for (const lang of langs) {
  for (const file of ['home', 'index'] as const) {
    test(`demo video on the ${lang} ${file} page plays muted in a loop`, async ({ page }) => {
      await page.goto(pagePath(lang, file));
      const video = page.locator('video.demo-video');
      await expect(video).toHaveCount(1);
      const suffix = lang === 'ja' ? '.ja' : '';
      await expect(video).toHaveAttribute('src', `${siteBase}videos/demo${suffix}.mp4`);
      await expect(video).toHaveAttribute('poster', `${siteBase}videos/demo${suffix}.jpg`);
      await expect(video).not.toHaveAttribute('controls', /.*/);
      // Browsers pause muted autoplay videos that are off screen.
      await video.scrollIntoViewIfNeeded();
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.readyState)).toBeGreaterThanOrEqual(2);
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.paused)).toBe(false);
      expect(await video.evaluate((v: HTMLVideoElement) => [v.muted, v.loop, v.autoplay])).toEqual([
        true,
        true,
        true,
      ]);
      await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.currentTime)).toBeGreaterThan(0);

      const poster = await page.request.get(`videos/demo${suffix}.jpg`);
      expect(poster.status()).toBe(200);
      expect(poster.headers()['content-type']).toContain('image/jpeg');
      const mp4 = await page.request.get(`videos/demo${suffix}.mp4`);
      expect(mp4.status()).toBe(200);
    });
  }
}

// AC-3, AC-10: removed pages are gone
test('the removed usage and mobile-monitor pages return 404', async ({ request }) => {
  for (const url of ['usage', 'mobile-monitor', 'usage.html', 'mobile-monitor.html', 'ja/usage', 'ja/mobile-monitor']) {
    const response = await request.get(url);
    expect(response.status(), url).toBe(404);
  }
  // The guide version of the mobile page is the replacement.
  expect((await request.get('guide/watch/remote-access')).status()).toBe(200);
});
