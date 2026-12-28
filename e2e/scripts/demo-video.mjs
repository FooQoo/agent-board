import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium, expect } from '@playwright/test';
import { setPreferences } from '../helpers/preferences.mjs';
import { binary, browserArgs, cli, lampChat, newPinnedContext } from './lib/sample-board.mjs';
import { captureLaunchOptions } from './lib/capture-fonts.mjs';
import { captureTracker } from './lib/capture-step.mjs';

// Records the English and Japanese demo videos from the real UI.
// Build web/ and the CLI first. Needs ffmpeg and ffprobe. Only disposable data is used.
const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
// AGBOARD_MEDIA_OUT points the videos at another folder, so a check run does not touch the repository's files.
const output = process.env.AGBOARD_MEDIA_OUT ? path.resolve(process.env.AGBOARD_MEDIA_OUT, 'videos') : path.join(repo, 'docs/public/videos');
const project = 'release-demo';
// The board has three earlier cards; the agent's plan adds tasks 4 to 6, and the first is followed.
const heroId = 4;
const maxBytes = 6 * 1024 * 1024;
const size = { width: 1280, height: 800 };
// The encoded video must be this long. The beats below add up to about 30 s of the recording, so there is a margin
// of several seconds on each side.
const minSeconds = 20;
const maxSeconds = 40;

/**
 * A deliberate pause of the recording for the person who watches the video: the pointer rests, a caption is read, a
 * change on the board is seen. It never waits for the app: every wait for the app is a condition (`expect`). Keep
 * the beats short, because they add up to the length of the video (see `maxSeconds`).
 */
async function holdForViewer(page, ms) {
  // biome-ignore lint/plugin: a recording beat for the viewer, not a wait for the app
  await page.waitForTimeout(ms);
}

// UI labels are the app's own; the rest is sample text in each language.
const copy = {
  en: {
    ui: { menu: 'Menu', lamp: 'Lamp', back: 'Back to board' },
    epic: 'LAUNCH', epicName: 'Product launch',
    plan: ['Decide the rollout approach', 'Write the release notes', 'Prepare the launch checklist'],
    earlier: { doneHuman: 'Approve the new logo', doneAi: 'Set up the staging site', todoHuman: 'Review the pricing page' },
    pricingBody: '## Goal\n\nConfirm the prices shown on the pricing page.\n\n## Next step\n\nCheck each plan against the price list, then approve the page.',
    body: '## Goal\n\nDecide how the launch reaches its first users.\n\n## Next step\n\nAgree the rollout approach, then record it in the plan.',
    checks: ['The rollout approach is decided', 'The plan is updated', 'The result is recorded'],
    reasons: { start: 'Start the rollout decision', running: 'Writing up the rollout approach' },
    captions: ['Ask in the chat; the agent plans tasks', 'It starts and reports as it goes',
      'Lamp shows which chat waits for you', 'It checks its conditions', 'Done automatically'],
  },
  ja: {
    ui: { menu: 'メニュー', lamp: 'ランプ', back: 'カンバンに戻る' },
    epic: 'LAUNCH', epicName: 'プロダクトの公開',
    plan: ['公開の進め方を決める', 'リリースノートを書く', '公開前のチェックリストを用意する'],
    earlier: { doneHuman: '新しいロゴを承認する', doneAi: 'ステージング環境を用意する', todoHuman: '料金ページを確認する' },
    pricingBody: '## 目的\n\n料金ページに載せる金額を確認する。\n\n## 次の作業\n\n各プランを価格表と見比べ、ページを承認する。',
    body: '## 目的\n\n最初の利用者へどう届けるかを決める。\n\n## 次の作業\n\n公開の進め方に合意し、計画に記録する。',
    checks: ['公開の進め方が決まっている', '計画を更新している', '結果を記録している'],
    reasons: { start: '公開の進め方の決定に着手する', running: '公開の進め方をまとめている' },
    captions: ['チャットで頼むと、エージェントがタスクに分ける', '着手して、進み具合を報告する',
      '待っているチャットはランプで分かる', '完了条件を確認する', '自動で完了'],
  },
};

function markdown(text, completed) {
  const items = text.checks
    .map((check, i) => `  - id: AC-${i + 1}\n    text: ${JSON.stringify(check)}\n    done: ${i < completed}`)
    .join('\n');
  return `---\nacceptance:\n${items}\n---\n\n${text.body}\n`;
}

function seed(home, text) {
  const meta = cli(home, ['project', 'create', project]).project;
  const run = (...args) => cli(home, ['--project', project, ...args]);
  const e = text.earlier;
  // Earlier work, so the board is not empty: two finished cards and one of yours still to do.
  run('add', e.doneHuman, '--assignee', 'human', '--actor', 'human');
  run('add', e.doneAi, '--assignee', 'ai', '--actor', 'human', `--desc=${markdown(text, 0)}`);
  run('mv', '2', 'doing', '--actor', 'ai');
  run('add', e.todoHuman, '--assignee', 'human', '--actor', 'human', `--desc=${text.pricingBody}`);
  for (const id of ['1', '2']) run('mv', id, 'done', '--actor', 'human', '--reason', 'Sample work completed');
  return meta.id;
}

async function freePort(preferred = 0) {
  const server = net.createServer();
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(preferred, '127.0.0.1', resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

async function stop(child) {
  if (!child || child.exitCode !== null || child.signalCode !== null) return;
  const exited = new Promise((resolve) => child.once('exit', resolve));
  child.kill('SIGTERM');
  await exited;
}

function tool(name, args) {
  const result = spawnSync(name, args, { encoding: 'utf8' });
  if (result.error || result.status !== 0) {
    throw new Error(`${name} failed (${result.status}): ${result.error?.message ?? result.stderr}`);
  }
  return result.stdout;
}

// Fixed overlays drawn by this script only: scene captions and a pointer (recordings hide the real cursor).
async function installOverlay(page) {
  await page.evaluate(() => {
    const style = document.createElement('style');
    style.textContent = `
      #demo-caption { position: fixed; left: 50%; bottom: 14px; transform: translate(-50%, 8px); z-index: 2147483647;
        max-width: calc(100% - 64px); padding: 9px 26px; border-radius: 999px; background: rgba(15, 23, 42, 0.92);
        color: #fff; font: 600 24px/1.3 system-ui, -apple-system, "Hiragino Sans", "Noto Sans CJK JP", sans-serif;
        letter-spacing: 0.01em; text-align: center; box-shadow: 0 8px 28px rgba(0, 0, 0, 0.35);
        opacity: 0; transition: opacity 0.35s ease, transform 0.35s ease; pointer-events: none; }
      #demo-caption[data-on="true"] { opacity: 1; transform: translate(-50%, 0); }
      #demo-pointer { position: fixed; left: 0; top: 0; width: 22px; height: 22px; margin: -4px 0 0 -4px;
        z-index: 2147483647; pointer-events: none; opacity: 0; transition: opacity 0.2s ease; }
      #demo-pointer svg { width: 100%; height: 100%; filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.5)); }`;
    document.head.append(style);
    const caption = document.createElement('div');
    caption.id = 'demo-caption';
    caption.setAttribute('aria-hidden', 'true');
    const pointer = document.createElement('div');
    pointer.id = 'demo-pointer';
    pointer.innerHTML = '<svg viewBox="0 0 24 24"><path d="M3 2l7.5 19 2.7-7.8L21 10.5z" fill="#fff" stroke="#111" stroke-width="1.6" stroke-linejoin="round"/></svg>';
    document.body.append(caption, pointer);
    document.addEventListener('mousemove', (event) => {
      pointer.style.opacity = '1';
      pointer.style.transform = `translate(${event.clientX}px, ${event.clientY}px)`;
    }, true);
  });
}

async function caption(page, textValue) {
  await page.evaluate((value) => {
    const element = document.getElementById('demo-caption');
    element.dataset.on = 'false';
    // The old caption fades out (the 0.35 s transition) before the new text fades in: a visual beat in the page.
    setTimeout(() => { element.textContent = value; element.dataset.on = 'true'; }, 250);
  }, textValue);
}

async function moveTo(page, locator) {
  const box = await locator.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 28 });
}

async function record(browser, locale, tmp) {
  const text = copy[locale];
  const home = path.join(tmp, `home-${locale}`);
  mkdirSync(home);
  const videoDir = path.join(tmp, `video-${locale}`);
  const track = captureTracker('demo-video', locale);
  let server;
  let context;
  try {
    const projectId = seed(home, text);
    const port = await freePort(Number(process.env.AGBOARD_MEDIA_PORT ?? 0));
    const origin = `http://127.0.0.1:${port}`;
    let stderr = '';
    server = spawn(binary, ['serve', '--port', String(port)], {
      cwd: home, stdio: ['ignore', 'ignore', 'pipe'],
      env: { ...process.env, AGBOARD_HOME: home, TZ: 'UTC', AGBOARD_WATCH: 'poll' },
    });
    server.stderr.on('data', (chunk) => { stderr += chunk; });
    await expect.poll(async () => {
      if (server.exitCode !== null) throw new Error(stderr);
      return fetch(`${origin}/api/health`).then((r) => r.ok).catch(() => false);
    }).toBe(true);
    const run = (...args) => cli(home, ['--project', project, ...args]);
    context = await newPinnedContext(browser, { viewport: size, recordVideo: { dir: videoDir, size } });
    // The language and theme are saved on the board, as the settings screen does.
    await setPreferences(origin, { locale, theme: { mode: 'light', accent: 'blue' } });
    const created = Date.now();
    const page = await context.newPage();
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.message));
    await page.goto(`${origin}/?project=${projectId}`);
    const lanes = page.locator('section.lane');
    const card = (id) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
    const task = card(heroId);
    await expect(lanes).toHaveCount(4);
    await expect(card(3)).toBeVisible();
    await installOverlay(page);
    await page.evaluate(async () => { await document.fonts.ready; });
    // Keep a card selected so the detail panel has content.
    await card(3).click();
    await page.mouse.move(size.width - 40, size.height - 120);
    await holdForViewer(page, 600);
    const start = (Date.now() - created) / 1000;

    track.at('scene-1-plan');
    // 1. You ask in the agent's chat, and the agent puts its plan on the board as an epic and its tasks.
    await caption(page, text.captions[0]);
    await holdForViewer(page, 1400);
    run('epic', 'add', text.epic, '--name', text.epicName, '--color', '#008FCC', '--actor', 'ai');
    for (const title of text.plan) {
      run('add', title, '--assignee', 'ai', '--actor', 'ai', '--epic', text.epic, `--desc=${markdown(text, 0)}`);
      await holdForViewer(page, 600);
    }
    await expect(task).toBeVisible();
    await holdForViewer(page, 800);
    await moveTo(page, task);
    await task.click();
    await page.mouse.move(size.width - 40, size.height - 120, { steps: 20 });
    await holdForViewer(page, 900);

    track.at('scene-2-work');
    // 2. The agent starts the first task and reports that it is working on it.
    await caption(page, text.captions[1]);
    await holdForViewer(page, 800);
    run('mv', String(heroId), 'doing', '--actor', 'ai', '--reason', text.reasons.start);
    run('state', String(heroId), 'running', '--actor', 'ai', '--reason', text.reasons.running);
    await expect(lanes.nth(2).getByRole('button', { name: new RegExp(`^#${heroId}(?!\\d)`) })).toBeVisible();
    await holdForViewer(page, 1800);

    track.at('scene-3-lamp');
    // 3. Lamp shows the chats of this computer, as the plugin's hook reports them, and which one waits for you.
    await caption(page, text.captions[2]);
    await holdForViewer(page, 600);
    const menu = page.getByRole('banner').getByRole('button', { name: text.ui.menu, exact: true });
    await moveTo(page, menu);
    await holdForViewer(page, 250);
    await menu.click();
    const lampItem = page.getByRole('menuitem', { name: text.ui.lamp, exact: true });
    await moveTo(page, lampItem);
    await holdForViewer(page, 250);
    await lampItem.click();
    const lamp = page.getByRole('region', { name: text.ui.lamp });
    await expect(lamp).toBeVisible();
    const launch = lampChat(home, 'product-launch');
    const site = lampChat(home, 'website');
    const docs = lampChat(home, 'docs-site');
    for (const chat of [launch, site, docs]) chat.send('UserPromptSubmit');
    launch.send('PreToolUse', { tool_name: 'Edit' });
    site.send('PreToolUse', { tool_name: 'Bash' });
    docs.send('Stop');
    await expect(lamp.locator('[data-state]')).toHaveCount(3);
    await holdForViewer(page, 1500);
    // The website chat asks to run a command: its card turns yellow and moves to the front.
    site.send('PermissionRequest', { tool_name: 'Bash' });
    await expect(lamp.locator('[data-state="waiting"]')).toHaveCount(1);
    await holdForViewer(page, 2200);
    const back = page.getByRole('button', { name: text.ui.back, exact: true });
    await moveTo(page, back);
    await holdForViewer(page, 250);
    await back.click();
    await expect(lanes).toHaveCount(4);
    await page.mouse.move(size.width - 40, size.height - 120, { steps: 20 });
    await holdForViewer(page, 600);

    track.at('scene-4-conditions');
    // 4. The agent checks the task's conditions one by one. Checking them alone does not complete the card.
    await caption(page, text.captions[3]);
    await holdForViewer(page, 600);
    for (let done = 1; done <= 3; done++) {
      run('edit', String(heroId), `--desc=${markdown(text, done)}`);
      await expect(task.locator('.acceptance-chip')).toContainText(`${done}/3`);
      await holdForViewer(page, 1000);
    }

    track.at('scene-5-done');
    // 5. The final result, recorded once every condition is checked, completes the card on its own.
    await caption(page, text.captions[4]);
    run('result', 'add', String(heroId), '--final', `--summary=${text.reasons.running}`, '--actor', 'ai');
    await expect(lanes.nth(3).getByRole('button', { name: new RegExp(`^#${heroId}(?!\\d)`) })).toBeVisible();
    await holdForViewer(page, 600);
    run('mv', String(heroId + 1), 'doing', '--actor', 'ai', '--reason', text.reasons.start);
    run('state', String(heroId + 1), 'running', '--actor', 'ai', '--reason', text.reasons.running);
    await holdForViewer(page, 1800);
    const end = (Date.now() - created) / 1000;
    expect(run('show', String(heroId)).task.taskStatus).toBe('done');
    expect(errors).toEqual([]);

    await context.close();
    context = undefined;
    const webm = readdirSync(videoDir).find((name) => name.endsWith('.webm'));
    return { webm: path.join(videoDir, webm), start, end };
  } catch (error) {
    throw track.fail(error);
  } finally {
    await context?.close().catch(() => undefined);
    await stop(server);
  }
}

function encode(source, start, end, suffix) {
  const mp4 = path.join(output, `demo${suffix}.mp4`);
  const poster = path.join(output, `demo${suffix}.jpg`);
  for (const crf of [23, 26, 29, 32, 35]) {
    tool('ffmpeg', ['-y', '-v', 'error', '-ss', start.toFixed(2), '-t', (end - start).toFixed(2), '-i', source,
      '-vf', 'fps=30,scale=1280:800:flags=lanczos,format=yuv420p', '-c:v', 'libx264', '-preset', 'slow',
      '-crf', String(crf), '-pix_fmt', 'yuv420p', '-an', '-movflags', '+faststart', mp4]);
    if (statSync(mp4).size <= maxBytes) break;
  }
  tool('ffmpeg', ['-y', '-v', 'error', '-ss', '10', '-i', mp4, '-frames:v', '1', '-q:v', '3', poster]);
  const probe = JSON.parse(tool('ffprobe', ['-v', 'error', '-show_entries', 'stream=codec_type,codec_name,pix_fmt',
    '-show_entries', 'format=duration', '-of', 'json', mp4]));
  const streams = probe.streams;
  const duration = Number(probe.format.duration);
  if (streams.length !== 1 || streams[0].codec_name !== 'h264' || streams[0].pix_fmt !== 'yuv420p') {
    throw new Error(`Unexpected streams in ${mp4}: ${JSON.stringify(streams)}`);
  }
  if (duration < minSeconds || duration > maxSeconds) {
    throw new Error(`Duration ${duration}s of ${mp4} is outside ${minSeconds}-${maxSeconds} s`);
  }
  if (statSync(mp4).size > maxBytes) throw new Error(`${mp4} is larger than 6 MB`);
  return { mp4, duration };
}

const tmp = mkdtempSync(path.join(os.tmpdir(), 'agboard-demo-'));
let browser;
try {
  mkdirSync(output, { recursive: true });
  browser = await chromium.launch(await captureLaunchOptions(browserArgs));
  for (const locale of ['en', 'ja']) {
    const { webm, start, end } = await record(browser, locale, tmp);
    const { mp4, duration } = encode(webm, start, end, locale === 'ja' ? '.ja' : '');
    console.log(`${locale}: wrote ${path.relative(repo, mp4)} (${duration.toFixed(1)} s, ${(statSync(mp4).size / 1024).toFixed(0)} KiB); no browser errors.`);
  }
} finally {
  await browser?.close();
  rmSync(tmp, { recursive: true, force: true });
}
