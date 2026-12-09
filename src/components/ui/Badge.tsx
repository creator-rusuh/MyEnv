import type { HTMLAttributes, ReactNode } from 'react';

export type BadgeTone = 'running' | 'warning' | 'error' | 'info' | 'neutral';

export interface BadgeProps extends HTMLAttributes<HTMLSpanElement> {
  tone?: BadgeTone;
  dot?: boolean;
  children?: ReactNode;
}

const TONE_CLASSES: Record<BadgeTone, string> = {
  running: 'bg-running-bg text-running-text border-running-border',
  warning: 'bg-warning-bg text-warning-text border-warning-border',
  error: 'bg-error-bg text-error-text border-error-border',
  info: 'bg-info-bg text-info-text border-info-border',
  neutral: 'bg-subtle text-muted border-border-subtle',
};

const DOT_CLASSES: Record<BadgeTone, string> = {
  running: 'bg-running-dot',
  warning: 'bg-warning-dot',
  error: 'bg-error-text',
  info: 'bg-brand-accent',
  neutral: 'bg-muted',
};

const DEFAULT_LABELS: Record<BadgeTone, string> = {
  running: 'Running',
  warning: 'Warning',
  error: 'Error',
  info: 'Info',
  neutral: 'Stopped',
};

export function Badge({
  tone = 'neutral',
  dot,
  className = '',
  children,
  ...rest
}: BadgeProps) {
  const showDot = dot ?? (tone === 'running' || tone === 'warning');

  return (
    <span
      data-tone={tone}
      className={[
        'inline-flex items-center gap-1.5 rounded-[var(--radius-pill)] border px-2 py-0.5 text-xs leading-4 font-medium whitespace-nowrap',
        TONE_CLASSES[tone],
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      {showDot ? (
        <span
          aria-hidden="true"
          className={['h-1.5 w-1.5 shrink-0 rounded-full', DOT_CLASSES[tone]].join(' ')}
        />
      ) : null}
      <span>{children ?? DEFAULT_LABELS[tone]}</span>
    </span>
  );
}
