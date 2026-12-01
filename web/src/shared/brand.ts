import { BRAND } from './brand.generated';

export { BRAND };

/** A browser storage key under the brand's identifier, such as `<id>.locale`. */
export function storageKey(name: string): string {
  return `${BRAND.id}.${name}`;
}

/** The name of a page `<meta>` the server fills in, such as `<id>-token`. */
export function metaName(name: string): string {
  return `${BRAND.id}-${name}`;
}

/** The name of an HTTP header the product defines, such as `x-<id>-token`. */
export function headerName(name: string): string {
  return `${BRAND.headerPrefix}${name}`;
}
