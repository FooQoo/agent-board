import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import wawoff2 from 'wawoff2';

// Fonts for the capture scripts. They run on a Linux runner, where Chromium would otherwise draw the product's
// font stacks (`system-ui`, `Helvetica Neue`, `Menlo`, `monospace`, Japanese text) with whatever the image has: DejaVu,
// Liberation, IPA. The captures should look like a Mac instead, so on Linux this module gives Chromium a private
// fontconfig setup that sees only three pinned open-licence families and maps every name the product's stacks use to them:
//
//   Latin     Inter           (close to SF Pro)
//   Japanese  Noto Sans JP    (close to Hiragino Kaku Gothic)
//   Code      Hack            (close to Menlo; both descend from Bitstream Vera Sans Mono)
//
// The files come from exact-version devDependencies of e2e/package.json (`@fontsource-variable/inter`,
// `@fontsource-variable/noto-sans-jp`, `hack-font`), so the lockfile pins their hashes and the same commit draws the
// same pixels. fontconfig cannot read WOFF2, so they are unpacked to TrueType in a temporary folder first. Nothing here is
// loaded by the product or shipped in a release. On macOS and Windows the system already has the target fonts, so the
// browser is left alone.

const require = createRequire(import.meta.url);
// Each package: where its WOFF2 files are, and which of them to use. Inter and Noto Sans JP are variable fonts, in slices by
// script; the italic and optical-size variants are not used by the product. Hack has four static styles.
const sources = [
  { name: '@fontsource-variable/inter', folder: 'files', pattern: /-wght-normal\.woff2$/ },
  { name: '@fontsource-variable/noto-sans-jp', folder: 'files', pattern: /-wght-normal\.woff2$/ },
  { name: 'hack-font', folder: 'build/web/fonts', pattern: /^hack-(regular|bold|italic|bolditalic)\.woff2$/ },
];

// The family names fontconfig reports for the variable files: its default instance is the thinnest one, so the
// Japanese family is listed as "Noto Sans JP Thin" next to its real name.
export const captureFonts = {
  sans: ['Inter', 'Noto Sans JP', 'Noto Sans JP Thin'],
  mono: ['Hack', 'Noto Sans JP', 'Noto Sans JP Thin'],
};

// Names that the product's stacks, and the browser's own defaults, ask for. Each is sent to the chosen families.
const sansNames = ['sans-serif', 'system-ui', 'ui-sans-serif', '-apple-system', 'BlinkMacSystemFont', 'Segoe UI', 'Roboto',
  'Helvetica Neue', 'Helvetica', 'Arial', 'Liberation Sans', 'DejaVu Sans', 'Noto Sans', 'Hiragino Sans',
  'Hiragino Kaku Gothic ProN', 'Hiragino Kaku Gothic Pro', 'Yu Gothic', 'Meiryo', 'IPAGothic', 'IPAPGothic', 'serif', 'ui-serif',
  'Georgia', 'Times New Roman', 'Liberation Serif', 'DejaVu Serif'];
const monoNames = ['monospace', 'ui-monospace', 'SF Mono', 'SFMono-Regular', 'Menlo', 'Monaco', 'Consolas', 'Courier New',
  'Liberation Mono', 'DejaVu Sans Mono'];

const strings = (names) => names.map((name) => `<string>${name}</string>`).join('');
const alias = (names, targets) => names.map((name) => `<match target="pattern">
  <test qual="any" name="family"><string>${name}</string></test>
  <edit name="family" mode="prepend" binding="strong">${strings(targets)}</edit>
</match>`).join('\n');

/**
 * The fontconfig file text. It scans only `fontDir`, and a pattern that names no family (the browser's `system-ui`
 * lookup) falls back to the sans families.
 */
export function fontconfigXml(fontDir, cache) {
  return `<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
<dir>${fontDir}</dir>
<cachedir>${cache}</cachedir>
${alias(sansNames, captureFonts.sans)}
${alias(monoNames, captureFonts.mono)}
</fontconfig>
`;
}

/** The pinned font files, resolved from e2e/node_modules. */
export function fontFiles() {
  return sources.flatMap(({ name, folder, pattern }) => {
    const dir = realpathSync(path.join(path.dirname(require.resolve(`${name}/package.json`)), folder));
    return readdirSync(dir).filter((file) => pattern.test(file)).sort().map((file) => path.join(dir, file));
  });
}

const emojiFonts = ['/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf', '/usr/share/fonts/noto/NotoColorEmoji.ttf'];

/** Unpacks the font files into `dir` as TrueType, and links the system's colour emoji font next to them when there is one. */
export async function writeFonts(dir, files = fontFiles()) {
  mkdirSync(dir, { recursive: true });
  for (const file of files) {
    const ttf = await wawoff2.decompress(readFileSync(file));
    writeFileSync(path.join(dir, `${path.basename(file, '.woff2')}.ttf`), ttf);
  }
  const emoji = emojiFonts.find((candidate) => existsSync(candidate));
  if (emoji) symlinkSync(emoji, path.join(dir, path.basename(emoji)));
  return dir;
}

/**
 * The environment for `chromium.launch({ env })`, or undefined where the system fonts are the Mac ones. It writes
 * the fonts and the fontconfig file into a new temporary folder. Set AGBOARD_CAPTURE_FONTS=system to keep the
 * system fonts on Linux, for example to see what a capture looked like before this module.
 */
export async function captureFontEnv() {
  if (process.platform !== 'linux' || process.env.AGBOARD_CAPTURE_FONTS === 'system') return undefined;
  const dir = mkdtempSync(path.join(os.tmpdir(), 'agboard-capture-fonts-'));
  const cache = path.join(dir, 'cache');
  mkdirSync(cache);
  const file = path.join(dir, 'fonts.conf');
  writeFileSync(file, fontconfigXml(await writeFonts(path.join(dir, 'fonts')), cache));
  return { ...process.env, FONTCONFIG_FILE: file, FONTCONFIG_PATH: dir, XDG_CACHE_HOME: cache };
}

/** The options for `chromium.launch` in a capture script. */
export async function captureLaunchOptions(args) {
  const env = await captureFontEnv();
  return env ? { args, env } : { args };
}
