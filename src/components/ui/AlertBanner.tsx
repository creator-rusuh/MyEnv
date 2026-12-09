import type { HTMLAttributes, ReactNode } from 'react';
import { AlertCircle, AlertTriangle, Info, X } from 'lucide-react';
import { MonoChip } from '@/components/ui/MonoChip';

export type AlertBannerTone = 'info' | 'warning' | 'error';

export interface AlertBannerProps extends HTMLAttributes<HTMLDivElement> {
  tone?: AlertBannerTone;
  title?: string;
  description?: ReactNode;
  code?: string;
  action?: ReactNode;
  onDismiss?: () => void;
  dismissLabel?: string;
}

const TONE_STYLE: Record<AlertBannerTone, string> = {
  info: 'bg-info-bg border-info-border text-info-text',
  warning: 'bg-warning-bg border-warning-border text-warning-text',
  error: 'bg-error-bg border-error-border text-error-text',
};

export function AlertBanner({
  tone = 'info',
  title,
  description,
  code,
  action,
  onDismiss,
  dismissLabel = 'Dismiss alert',
  className = '',
  children,
  ...rest
}: AlertBannerProps) {
  const Icon = tone === 'error' ? AlertCircle : tone === 'warning' ? AlertTriangle : Info;

  return (
    <div
      role={tone === 'error' ? 'alert' : 'status'}
      data-tone={tone}
      className={[
        'flex flex-wrap items-start gap-3 rounded-[var(--radius-control)] border px-3 py-2.5 text-[13px] leading-5',
        TONE_STYLE[tone],
        className,
      ]
        .filter(Boolean)
        .join(' ')}
      {...rest}
    >
      <Icon className="mt-0.5 h-4 w-4 shrink-0" strokeWidth={1.5} aria-hidden="true" />
      <div className="min-w-0 flex-1 space-y-1">
        <div className="flex flex-wrap items-center gap-2">
          {title ? <p className="font-semibold text-primary">{title}</p> : null}
          {code ? <MonoChip>{code}</MonoChip> : null}
        </div>
        {description ? <div className="text-xs leading-4 text-primary">{description}</div> : null}
        {children}
      </div>

      {action ? <div className="flex shrink-0 items-center gap-2">{action}</div> : null}

      {onDismiss ? (
        <button
          type="button"
          onClick={onDismiss}
          aria-label={dismissLabel}
          className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-[var(--radius-chip)] text-current hover:bg-hover cursor-pointer"
        >
          <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
        </button>
      ) : null}
    </div>
  );
}
