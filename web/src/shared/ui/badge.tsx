import type * as React from 'react';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/shared/lib/classnames/utils';
import { Slot } from 'radix-ui';

const badgeVariants = cva(
  'inline-flex w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border whitespace-nowrap [&>svg]:pointer-events-none [&>svg]:size-3',
  {
    variants: {
      variant: {
        default: 'border-primary bg-primary text-primary-foreground',
        secondary: 'border-secondary bg-secondary text-foreground',
        outline: 'border-border bg-transparent text-[var(--r-text2)]',
        muted: 'border-border bg-transparent text-muted-foreground',
        pending: 'border-[var(--r-pend-bd)] bg-[var(--r-pend-bg)] text-[var(--r-pend-tx)]',
        destructive: 'border-destructive bg-transparent text-destructive',
        accent: 'border-primary bg-accent text-primary',
      },
      // `count` is a round number badge, such as the unread count on a navigation icon.
      size: {
        default: 'h-[22px] px-2.5 text-xs font-medium',
        count: 'h-[18px] min-w-[18px] justify-center px-1 text-[10px] leading-none font-bold',
      },
    },
    defaultVariants: {
      variant: 'secondary',
      size: 'default',
    },
  },
);

function Badge({
  className,
  variant = 'secondary',
  size = 'default',
  asChild = false,
  ...props
}: React.ComponentProps<'span'> & VariantProps<typeof badgeVariants> & { asChild?: boolean }) {
  const Comp = asChild ? Slot.Root : 'span';

  return (
    <Comp
      data-slot="badge"
      data-variant={variant}
      className={cn(badgeVariants({ variant, size }), className)}
      {...props}
    />
  );
}

export { Badge, badgeVariants };
