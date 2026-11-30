import type * as React from 'react';
import { cn } from '@/shared/lib/classnames/utils';

function Textarea({ className, ...props }: React.ComponentProps<'textarea'>) {
  return (
    <textarea
      data-slot="textarea"
      // These fields take free text (requests, notes, answers), never an address or a contact:
      // keep the phone keyboard from offering "AutoFill contact" and saved addresses.
      autoComplete="off"
      data-form-type="other"
      data-lpignore="true"
      data-1p-ignore=""
      className={cn(
        'flex field-sizing-content min-h-16 w-full rounded-lg border border-input bg-background px-3 py-2.5 text-[13px] leading-normal text-foreground transition-colors outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-2 focus-visible:ring-ring/30 disabled:cursor-not-allowed disabled:opacity-50 aria-invalid:border-destructive aria-invalid:ring-destructive/20',
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
