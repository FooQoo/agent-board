import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

/** The repository's brand definition: flat `key = "value"` lines, read by every build. */
const BRAND_FILE = fileURLToPath(new URL('../brand.toml', import.meta.url));

export function readBrand(): Record<string, string> {
  const values: Record<string, string> = {};
  for (const line of readFileSync(BRAND_FILE, 'utf8').split('\n')) {
    const match = line.match(/^\s*([a-z_]+)\s*=\s*"(.*)"\s*$/);
    if (match?.[1] !== undefined && match[2] !== undefined) values[match[1]] = match[2];
  }
  return values;
}

export const brand = readBrand();

/** The placeholders the server fills in `index.html`: the session token and the build ID. */
export const TOKEN_PLACEHOLDER = `{{${brand.env_prefix}TOKEN}}`;
export const BUILD_ID_PLACEHOLDER = `{{${brand.env_prefix}BUILD_ID}}`;

/** Writes the brand's names into `index.html`, where `%BRAND_NAME%` and the like stand. */
export function brandHtml(): Plugin {
  return {
    name: 'brand-html',
    transformIndexHtml: {
      order: 'pre',
      handler: (html) =>
        html
          .replaceAll('%BRAND_NAME%', brand.name ?? '')
          .replaceAll('%BRAND_SHORT_NAME%', brand.short_name ?? '')
          .replaceAll('%BRAND_ID%', brand.id ?? '')
          .replaceAll('%BRAND_ENV_PREFIX%', brand.env_prefix ?? ''),
    },
  };
}
