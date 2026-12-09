import type { ButtonHTMLAttributes, ReactNode, Ref } from 'react';

export type ButtonVariant = 'primary' | 'outline' | 'destructive' | 'ghost';
export type ButtonSize = 'sm' | 'md' | 'icon';

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  ref?: Ref<HTMLButtonElement>;
  children?: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary: [
    'bg-brand-cta text-brand-cta-ink border border-transparent font-semibold',
    'hover:bg-brand-cta-hover',
    'disabled:bg-disabled-bg disabled:text-disabled-text disabled:border-border-subtle',
  ].join(' '),
  outline: [
    'bg-elevated text-primary border border-border-strong font-medium',
    'hover:bg-hover',
    'disabled:bg-disabled-bg disabled:text-disabled-text disabled:border-border-subtle',
  ].join(' '),
  destructive: [
    'bg-elevated text-error-text border border-error-border font-medium',
    'hover:bg-error-bg',
    'disabled:bg-disabled-bg disabled:text-disabled-text disabled:border-border-subtle',
  ].join(' '),
  ghost: [
    'bg-transparent text-primary border border-transparent font-medium',
    'hover:bg-hover',
    'disabled:bg-transparent disabled:text-disabled-text',
  ].join(' '),
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: 'h-7 px-3 text-xs gap-1.5',
  md: 'h-[34px] px-4 text-[13px] gap-2',
  icon: 'h-7 w-7 p-0 justify-center',
};

export function Button({
  variant = 'outline',
  size = 'md',
  type = 'button',
  ref,
  className = '',
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      ref={ref}
      type={type}
      className={[
        'inline-flex shrink-0 items-center justify-center rounded-[var(--radius-control)] whitespace-nowrap select-none',
        'transition-colors duration-150 ease-[var(--ease-standard)]',
        'cursor-pointer disabled:cursor-not-allowed',
        VARIANT_CLASSES[variant],
        SIZE_CLASSES[size],
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      {children}
    </button>
  );
}
