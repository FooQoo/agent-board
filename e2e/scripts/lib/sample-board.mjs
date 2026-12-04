import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect } from '@playwright/test';
import { installFakeAgents } from '../../helpers/agents/install.mjs';
import { fixedInstant, pinClock } from '../../helpers/clock.mjs';
import { connectFixtureAgent, fixtureEnv } from '../../helpers/fixture-agent.mjs';
import { buildPhoneBackend, startPhoneEntrance } from '../../helpers/phone-entrance.mjs';

// Shared disposable sample board for the screenshot scripts. Build web/ and the CLI first.
export const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
export const binary = process.env.AGBOARD_E2E_BINARY ?? path.join(repo, 'target/debug/agboard');
export const project = 'website-launch';

// The one instant every capture treats as now, so two captures of the same commit show the same dates and times. It is
// the instant the E2E suite pins its browser to (e2e/helpers/clock.mjs). The CLI and the server read it from
// AGBOARD_FIXED_NOW (they inherit this process's environment), and `newPinnedContext` gives the browser the same
// time. Set it before any child process starts.
export const FIXED_NOW = fixedInstant;
process.env.AGBOARD_FIXED_NOW = FIXED_NOW;

// Chromium flags that keep the rasterizer from varying: software rendering, no LCD text, no font hinting.
export const browserArgs = ['--disable-gpu', '--disable-lcd-text', '--font-render-hinting=none'];

/**
 * A browser context in the UTC time zone whose pages all read FIXED_NOW as the time (the E2E suite's `pinClock`);
 * timers still run. `options` are the context options: viewport, touch, video, and so on.
 */
export async function newPinnedContext(browser, options) {
  const context = await browser.newContext({ timezoneId: 'UTC', ...options });
  await pinClock(context);
  return context;
}

export const copy = {
  en: {
    design: 'Design and review', launch: 'Website launch',
    titles: ['Review the visual design', 'Build the landing page', 'Choose the launch approach',
      'Write the setup guide', 'Prepare release notes', 'Add the project structure',
      'Verify the contact form', 'Check the mobile layout'],
    question: 'How should we launch the new website?',
    choices: ['Share a preview first', 'Publish when checks pass'],
    body: '## Goal\n\nChoose a launch approach that gives the team useful feedback.\n\n## Next step\n\nRecord the agreed launch approach and prepare a release checklist.',
    checks: ['The goal is clear', 'The work has been verified', 'The result is recorded'],
    plan: '# Website launch\n\n## Goal\n\nPublish a clear, useful website and collect feedback from its first readers.\n\n## Work order\n\nChoose the launch approach, write the setup guide, verify the contact form, then prepare release notes.\n\n## Verification\n\nReview the desktop and mobile layouts. Check the contact flow and record the results before completing each task.',
    epicChecks: ['The launch approach is agreed', 'Desktop and mobile checks pass', 'The release is ready'],
    tab: 'Conditions', ready: 'Connected · Current',
    workNote: 'Reviewed the launch options and recorded the decision criteria.',
    proposal: {
      epic: 'Support page', tasks: ['Draft the support page', 'Review the support copy'],
      goal: '# Support page\n\n## Goal\n\nGive visitors one place to find help and reach the team.',
      question: 'Which support channel should the page show first?', choices: ['Email', 'Chat'],
      request: 'Please add a short FAQ to the website, with the three questions we hear most.',
    },
  },
  ja: {
    design: 'デザインと確認', launch: 'Webサイトの公開',
    titles: ['画面のデザインを確認する', 'ランディングページを実装する', '公開の進め方を決める',
      'セットアップガイドを書く', 'リリースノートを準備する', 'プロジェクト構成を整える',
      'お問い合わせフォームを確認する', 'モバイルのレイアウトを確認する'],
    question: 'Webサイトをどのように公開しますか？',
    choices: ['先にプレビューを共有する', '確認が終わったら一般公開する'],
    body: '## 目的\n\n最初の利用者から意見を集められる公開方法を決める。\n\n## 次の作業\n\n合意した公開方法を記録し、公開前のチェックリストを準備する。',
    checks: ['目的が明確になっている', '動作を確認している', '結果を記録している'],
    plan: '# Webサイトの公開\n\n## 目的\n\n分かりやすく役に立つWebサイトを公開し、最初の利用者から意見を集める。\n\n## 進め方\n\n公開方法を決め、セットアップガイドを書き、お問い合わせフォームを確認してからリリースノートを準備する。\n\n## 確認方法\n\nPCとモバイルのレイアウトを確認する。各タスクの完了前にフォームの動作と確認結果を記録する。',
    epicChecks: ['公開方法が決まっている', 'PCとモバイルの確認が終わっている', '公開準備が整っている'],
    tab: '完了条件', ready: '接続中 · 最新',
    workNote: '公開方法を比較し、判断に使う条件を記録しました。',
    proposal: {
      epic: 'サポートページ', tasks: ['サポートページを書く', 'サポートページの文面を確認する'],
      goal: '# サポートページ\n\n## ゴール\n\n訪問者が困ったときに、助けを探してチームに連絡できる場所を用意する。',
      question: 'サポートページで最初に見せる連絡手段はどれにしますか？', choices: ['メール', 'チャット'],
      request: 'Webサイトに、よく聞かれる3つの質問をまとめた短いFAQを追加してください。',
    },
  },
};

export function markdown(body, checks, completed, priority) {
  const items = checks.map((text, i) => `  - id: AC-${i + 1}\n    text: ${JSON.stringify(text)}\n    done: ${i < completed}`).join('\n');
  return `---\nacceptance:\n${items}\n${priority ? `priority: ${JSON.stringify(priority)}\n` : ''}---\n\n${body}\n`;
}

export function connectSampleAgent(home, projectName) {
  connectFixtureAgent(home, projectName, buildPhoneBackend());
}

export function cli(home, args) {
  const result = spawnSync(binary, [...args, '--json'], {
    cwd: home, env: fixtureEnv(home, args[0] === '--project' ? args[1] : undefined), encoding: 'utf8',
  });
  if (result.status !== 0) throw new Error(`${args[0]} failed: ${result.stderr || result.stdout}`);
  return JSON.parse(result.stdout);
}

/** Marks the first-run guide of a data area as skipped, so the screenshots show the board and not the guide. */
function skipGuide(home) {
  const internal = path.join(home, 'shared', '.internal');
  mkdirSync(internal, { recursive: true });
  writeFileSync(
    path.join(internal, 'onboarding.json'),
    JSON.stringify({ formatVersion: 2, status: 'skipped' }),
  );
}

export function seed(home, text) {
  skipGuide(home);
  const meta = cli(home, ['project', 'create', project]).project;
  const run = (...args) => cli(home, ['--project', project, ...args]);
  for (const [id, name, color] of [['DESIGN', text.design, '#7C3AED'], ['LAUNCH', text.launch, '#008FCC']]) {
    run('epic', 'add', id, '--name', name, '--color', color, '--actor', 'human');
  }
  for (let i = 0; i < text.titles.length; i++) {
    const done = i === 5 || i === 7;
    const owner = i === 0 || i === 7 ? 'human' : 'ai';
    run('add', text.titles[i], '--assignee', owner, '--actor', 'human',
      '--epic', [0, 1, 7].includes(i) ? 'DESIGN' : 'LAUNCH',
      `--desc=${markdown(text.body, text.checks, done ? 3 : i === 1 ? 2 : 1)}`);
  }
  connectSampleAgent(home, project);
  for (const id of [2, 3, 7]) run('mv', String(id), 'doing', '--actor', 'ai', '--reason', 'Start sample work');
  run('state', '2', 'running', '--actor', 'ai', '--reason', 'Build the landing page');
  run('history', 'add', '3', `--reason=${text.workNote}`);
  run('message', 'ask', '--actor', 'ai', '--task', '3', '--no-wait', '--kind', 'decision', '--questions-json', JSON.stringify({
    questions: [{ body: text.question, choices: text.choices.map((label, i) => ({ id: `option-${i + 1}`, label })) }],
  }));
  // AI card #6 has every condition checked; its final result lets it complete automatically at server startup.
  run('result', 'add', '6', '--final', `--summary=${text.workNote}`, '--actor', 'ai');
  // This is a disposable human-owned sample.
  run('mv', '8', 'done', '--actor', 'human', '--reason', 'Sample mobile review completed');
  const plan = () => `${text.plan}\n\n## ${text === copy.ja ? '参考条件' : 'Reference conditions'}\n\n${text.epicChecks.map((check, i) => `- [${i === 0 ? 'x' : ' '}] ${check}`).join('\n')}\n`;
  run('epic', 'edit', 'LAUNCH', `--document=${plan()}`);
  run('epic', 'edit', 'DESIGN', `--document=${plan()}`);
  // The work order is the epic's waves, one task per wave here.
  run('epic', 'edit', 'LAUNCH', '--waves', '3', '4', '7', '5', '6');
  run('epic', 'edit', 'DESIGN', '--waves', '1', '2', '8');
  return meta.id;
}

/**
 * An epic with draft tasks the AI added, a question about them and a request the person sent, so the board shows
 * its Messages band and the draft cards in Todo next to the sample question. Call it after `seed`.
 */
export function seedProposal(home, text) {
  const run = (...args) => cli(home, ['--project', project, ...args]);
  const { proposal } = text;
  run('epic', 'add', 'SUPPORT', '--name', proposal.epic, '--color', '#E11D48', '--actor', 'ai');
  run('epic', 'edit', 'SUPPORT', `--document=${`${proposal.goal}\n`}`);
  const first = run('add', proposal.tasks[0], '--assignee', 'ai', '--actor', 'ai', '--epic', 'SUPPORT',
    `--desc=${markdown(text.body, text.checks, 0)}`);
  run('add', proposal.tasks[1], '--assignee', 'human', '--actor', 'ai', '--epic', 'SUPPORT',
    `--desc=${markdown(text.body, text.checks, 0)}`);
  run('message', 'ask', '--actor', 'ai', '--task', String((first.task ?? first).id), '--no-wait', '--kind', 'decision', '--questions-json', JSON.stringify({
    questions: [{ body: proposal.question, choices: proposal.choices.map((label, i) => ({ id: `channel-${i + 1}`, label })) }],
  }));
  run('message', 'send', '--actor', 'human', `--text=${proposal.request}`);
}

export async function freePort(preferred = 0) {
  const server = net.createServer();
  await new Promise((resolve, reject) => { server.once('error', reject); server.listen(preferred, '127.0.0.1', resolve); });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

/**
 * The shared fake `claude`, `codex` and provider commands (see e2e/helpers/agents) in `dir/agent-bin`, for the board's
 * server to find on PATH: give `fake.env` to the server. Sending a request that names no card starts a planning
 * session of the tool of the first agent with the planning role, and a machine that only records (a CI runner) has
 * neither agent. The `quiet` script starts and ends the session cleanly without doing anything, so the capture
 * puts the plan on the board itself; pass another script name to let the fake do the work.
 */
export function fakeAgents(dir, script = 'quiet') {
  const fake = installFakeAgents(path.join(dir, 'agent-bin'), { binary });
  fake.useScript(script);
  return fake;
}

/**
 * Sets the tool of the project's first agent (Settings does the same), so a request without a card can start a
 * planning session. `origin` is the running board.
 */
export async function setFirstAgentTool(origin, home, projectName, projectId, tool = 'claude-code') {
  const { agents } = cli(home, ['--project', projectName, 'agent', 'ls']);
  const agent = agents.find((candidate) => candidate.archivedAt === null && candidate.roles.planning);
  if (!agent) throw new Error('The sample project has no agent with the planning role');
  const html = await (await fetch(`${origin}/`)).text();
  const token = html.match(/<meta name="agboard-token" content="([^"]*)"/)?.[1];
  if (!token) throw new Error(`no write token in the page at ${origin}`);
  const response = await fetch(`${origin}/api/projects/${projectId}/agents/${agent.id}`, {
    method: 'PATCH',
    headers: { 'Content-Type': 'application/json', Origin: origin, 'Sec-Fetch-Site': 'same-origin', 'X-Agboard-Token': token },
    body: JSON.stringify({ tool }),
  });
  if (!response.ok) throw new Error(`Setting the agent's tool failed: ${response.status} ${await response.text()}`);
}

/** Stops what `startServer` returned: the phone entrance, or any child process. */
export async function stop(server) {
  if (typeof server?.stop === 'function') return server.stop();
  if (!server || server.exitCode !== null || server.signalCode !== null) return undefined;
  const exited = new Promise((resolve) => server.once('exit', resolve));
  server.kill('SIGTERM');
  return exited;
}

export async function settle(page) {
  await page.evaluate(async () => {
    await document.fonts.ready;
    const running = document.getAnimations();
    // A spinner repeats forever: hold it at its first frame, so every capture shows the same one.
    for (const a of running.filter((x) => x.effect?.getComputedTiming().iterations === Infinity)) {
      a.pause();
      a.currentTime = 0;
    }
    await Promise.all(running
      .filter((a) => a.effect?.getComputedTiming().iterations !== Infinity)
      .map((a) => a.finished.catch(() => undefined)));
  });
  await page.mouse.move(0, 0);
  // Some motion lies outside the Web Animations API (requestAnimationFrame, the last frames of a fade). Poll until
  // three screenshots in a row, 250 ms apart, match, so the one that is saved shows the finished state. A screen that
  // never stops moving is saved as it is after 10 s, with a warning, as before.
  let previous = await page.screenshot();
  let same = 0;
  try {
    await expect.poll(async () => {
      const current = await page.screenshot();
      same = current.equals(previous) ? same + 1 : 0;
      previous = current;
      return same;
    }, { intervals: [250], timeout: 10_000 }).toBeGreaterThanOrEqual(2);
  } catch {
    console.warn('settle: the screen was still changing after 10 s; capturing it as it is.');
  }
}

/**
 * Starts the board for the scripts: the PC board on loopback (`origin`) and the phone screen behind
 * the ngrok entrance stand-in (`remote`), both over `home`. No connection to ngrok is made. The server runs with the
 * shared fake `claude`, `codex` and provider commands first on its PATH (see `fakeAgents`), so a capture never
 * reaches a real agent and a runner without one records the same. `fake` is their handle.
 */
export async function startServer(home, script = 'quiet') {
  const agentsDir = mkdtempSync(path.join(os.tmpdir(), 'agboard-capture-agents-'));
  const fake = fakeAgents(agentsDir, script);
  const entrance = await startPhoneEntrance(home, { env: fake.env });
  const stopEntrance = entrance.stop;
  entrance.stop = async () => {
    await stopEntrance();
    rmSync(agentsDir, { recursive: true, force: true });
  };
  return { server: entrance, origin: entrance.pcOrigin, remote: entrance.phoneOrigin, fake };
}
