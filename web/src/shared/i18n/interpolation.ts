import { BRAND } from '../brand';

/** How every translation instance fills in text: a text that names the product holds `{{brand}}`. */
export const INTERPOLATION = {
  escapeValue: false,
  defaultVariables: { brand: BRAND.name },
};
