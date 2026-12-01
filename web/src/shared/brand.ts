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

/** The name of an HTTP header the product defines, such as `X-<Id>-Token`. */
export function headerName(name: string): string {
  const capitalized = (part: string) => part.charAt(0).toUpperCase() + part.slice(1);
  return `${BRAND.headerPrefix}${name}`.split('-').map(capitalized).join('-');
}
