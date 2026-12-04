import { existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { repoRoot } from './helpers/cli';
import { buildPhoneBackend } from './helpers/phone-entrance.mjs';

function run(command: string, args: string[]): void {
  const result = spawnSync(command, args, { cwd: repoRoot, stdio: 'inherit' });
  if (result.status !== 0) {
    throw new Error(`${command} ${args.join(' ')} failed with ${result.status}`);
  }
}

// On CI the e2e-build job builds the binaries once and hands them to every shard, because the Playwright image has no
// Rust toolchain. A shard only checks that they are where the workflow says; it never builds.
function checkPrebuilt(): void {
  for (const name of ['AGBOARD_E2E_BINARY', 'AGBOARD_E2E_PHONE_BACKEND']) {
    const file = process.env[name];
    if (!file) throw new Error(`AGBOARD_E2E_PREBUILT=1 requires ${name} to name a prebuilt file, but ${name} is not set`);
    if (!existsSync(file)) throw new Error(`AGBOARD_E2E_PREBUILT=1 expects the e2e-build artifact at ${name}=${file}, but the file does not exist`);
  }
}

// Locally the binary embeds web/dist, so the screen is built first. Every run builds what the specs use, so one spec
// can be run alone: `pnpm --dir e2e exec playwright test tests/board/lanes.spec.ts --project chromium`.
function buildLocally(): void {
  run('corepack', ['pnpm', '--dir', 'web', 'build']);
  run('cargo', ['build']);
  // Building the phone backend links target/debug/agboard again, so it happens here, before the workers use it.
  process.env.AGBOARD_E2E_PHONE_BACKEND = buildPhoneBackend();
}

// Runs once for the whole run. Each worker then starts its own serve and data area (helpers/fixtures.ts).
export default async function globalSetup(): Promise<void> {
  if (process.env.AGBOARD_E2E_PREBUILT === '1') checkPrebuilt();
  else buildLocally();
}
