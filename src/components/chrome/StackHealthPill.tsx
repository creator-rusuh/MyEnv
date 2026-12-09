import { ShieldCheck, ShieldAlert } from 'lucide-react';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type HelperStatus } from '@/stores/useAppStore';

export interface StackHealthPillProps {
  collapsed?: boolean;
  onClick?: () => void;
  className?: string;
}

const HELPER_DOT: Record<HelperStatus, string> = {
  daemon_active: 'bg-running-dot',
  uac_mode: 'bg-warning-dot',
  degraded: 'bg-error-text',
};

export function StackHealthPill({
  collapsed = false,
  onClick,
  className = '',
}: StackHealthPillProps) {
  const { t } = useI18n();
  const activeGroup = useAppStore((s) => s.activeGroup);
  const masterPowerOn = useAppStore((s) => s.masterPowerOn);

  const helperLabel =
    activeGroup.helperStatus === 'daemon_active'
      ? t('health.daemonActive')
      : activeGroup.helperStatus === 'uac_mode'
        ? t('health.uacMode')
        : t('health.degraded');

  const summaryText = masterPowerOn
    ? t('health.runningSummary', {
        count: activeGroup.runningCount,
        port: activeGroup.mcpPort,
      })
    : t('health.stoppedSummary', { port: activeGroup.mcpPort });

  const StatusIcon =
    activeGroup.helperStatus === 'degraded' ? ShieldAlert : ShieldCheck;

  if (collapsed) {
    return (
      <button
        type="button"
        data-testid="stack-health-pill"
        onClick={onClick}
        title={`${summaryText} · ${helperLabel}`}
        aria-label={`${summaryText} · ${helperLabel}`}
        className={[
          'relative mx-auto flex h-9 w-9 items-center justify-center rounded-[var(--radius-control)] border border-border-subtle bg-elevated text-primary',
          'transition-colors duration-150 ease-[var(--ease-standard)] hover:bg-hover cursor-pointer',
          className,
        ]
          .filter(Boolean)
          .join(' ')}
      >
        <StatusIcon
          className={
            activeGroup.helperStatus === 'degraded'
              ? 'h-4 w-4 text-error-text'
              : 'h-4 w-4 text-running-text'
          }
          strokeWidth={1.5}
          aria-hidden="true"
        />
        <span
          aria-hidden="true"
          className={[
            'absolute end-1.5 top-1.5 h-2 w-2 rounded-full',
            masterPowerOn ? HELPER_DOT[activeGroup.helperStatus] : 'bg-muted',
          ].join(' ')}
        />
      </button>
    );
  }

  return (
    <button
      type="button"
      data-testid="stack-health-pill"
      onClick={onClick}
      className={[
        'flex w-full flex-col gap-1 rounded-[var(--radius-control)] border border-border-subtle bg-elevated px-2.5 py-2 text-start',
        'transition-colors duration-150 ease-[var(--ease-standard)] hover:bg-hover cursor-pointer',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <div className="flex items-center gap-2">
        <span
          aria-hidden="true"
          className={[
            'h-2 w-2 shrink-0 rounded-full',
            masterPowerOn ? 'bg-running-dot' : 'bg-muted',
          ].join(' ')}
        />
        <span className="font-mono-ops truncate text-xs font-medium text-primary">
          <bdi dir="ltr">{summaryText}</bdi>
        </span>
      </div>
      <div className="flex items-center gap-1.5 text-xs leading-4 text-muted">
        <StatusIcon
          className={[
            'h-3.5 w-3.5 shrink-0',
            activeGroup.helperStatus === 'degraded'
              ? 'text-error-text'
              : activeGroup.helperStatus === 'uac_mode'
                ? 'text-warning-text'
                : 'text-running-text',
          ].join(' ')}
          strokeWidth={1.5}
          aria-hidden="true"
        />
        <span className="truncate">{helperLabel}</span>
      </div>
    </button>
  );
}
