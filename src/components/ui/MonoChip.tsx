import type { HTMLAttributes, ReactNode } from 'react';

export interface MonoChipProps extends HTMLAttributes<HTMLSpanElement> {
  asKbd?: boolean;
  emphasis?: 'muted' | 'primary';
  children?: ReactNode;
}

export function MonoChip({
  asKbd = false,
  emphasis = 'muted',
  className = '',
  children,
  ...rest
}: MonoChipProps) {
  const sharedClass = [
    'font-mono-ops inline-flex items-center rounded-[var(--radius-chip)] border border-border-subtle bg-subtle px-1.5 py-0.5 font-medium',
    emphasis === 'primary' ? 'text-primary' : 'text-muted',
    className,
  ]
    .filter(Boolean)
    .join(' ');

  if (asKbd) {
    return (
      <kbd className={sharedClass} {...rest}>
        <bdi dir="ltr">{children}</bdi>
      </kbd>
    );
  }

  return (
    <span className={sharedClass} {...rest}>
      <bdi dir="ltr">{children}</bdi>
    </span>
  );
}
