import type * as React from 'react';
import './row-button.css';

/**
 * A row, a tile, a tab, a drawer handle or a picture opener: a button that is not a button shape,
 * so the caller's class draws its box. The part gives what every such control shares: the pointer
 * cursor (a plain arrow when disabled), a type that never submits a form, and the app's one focus
 * ring (the global `:focus-visible` rule, see the `--focus-ring` tokens). Use `Button` for anything
 * that has a button's height and radius.
 */
function RowButton({ type = 'button', ...props }: React.ComponentProps<'button'>) {
  return <button data-slot="row-button" type={type} {...props} />;
}

/** A button drawn as an inline text link, such as "Clear" or "End guide" in a line of text. */
function LinkButton({ type = 'button', ...props }: React.ComponentProps<'button'>) {
  return <button data-slot="link-button" type={type} {...props} />;
}

export { LinkButton, RowButton };
