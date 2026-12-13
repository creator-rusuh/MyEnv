import { useId } from 'react';
import {
  AlertTriangle,
  ArrowRightLeft,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Skull,
  X,
} from 'lucide-react';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { computeSafeShiftPort } from '@/features/services/portConflict';
import type { PortConflictDiagnosis } from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';

export interface PortConflictBannerProps {
  conflicts: PortConflictDiagnosis[];
  onShiftPorts?: (conflict: PortConflictDiagnosis, targetPort: number) => void;
  onInspectHelper?: (conflict: PortConflictDiagnosis) => void;
  onTerminateUserProcess?: (conflict: PortConflictDiagnosis) => void;
  onRefresh?: () => void;
  onDismiss?: () => void;
  isBusy?: boolean;
  className?: string;
}

export function PortConflictBanner({
  conflicts,
  onShiftPorts,
  onInspectHelper,
  onTerminateUserProcess,
  onRefresh,
  onDismiss,
  isBusy = false,
  className = '',
}: PortConflictBannerProps) {
  const { t } = useI18n();
  const baseId = useId();

  if (conflicts.length === 0) {
    return null;
  }

  return (
    <section
      role="region"
      aria-label={t('portConflict.bannerTitle', { count: conflicts.length })}
      data-testid="port-conflict-banner"
      className={[
        'rounded-[var(--radius-card)] border border-warning-border bg-warning-bg p-4 text-primary',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 items-start gap-2.5">
          <AlertTriangle
            className="mt-0.5 h-4 w-4 shrink-0 text-warning-text"
            strokeWidth={1.5}
            aria-hidden="true"
          />
          <div className="min-w-0 space-y-0.5">
            <h2 className="text-[14px] leading-5 font-semibold text-primary">
              {t('portConflict.bannerTitle', { count: conflicts.length })}
            </h2>
            <p className="text-xs leading-4 text-muted">{t('portConflict.bannerSubtitle')}</p>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {onRefresh ? (
            <Button variant="outline" size="sm" onClick={onRefresh} disabled={isBusy}>
              <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('portConflict.recheck')}</span>
            </Button>
          ) : null}
          {onDismiss ? (
            <Button
              variant="ghost"
              size="icon"
              aria-label={t('portConflict.dismiss')}
              title={t('portConflict.dismiss')}
              onClick={onDismiss}
            >
              <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            </Button>
          ) : null}
        </div>
      </div>

      <div className="mt-3 space-y-3">
        {conflicts.map((conflict, index) => {
          const isPid4 = conflict.liveOwner.isPid4HttpSys || conflict.liveOwner.pid <= 4;
          const pid4ReasonId = `${baseId}-pid4-reason-${index}`;
          const targetShiftPort = computeSafeShiftPort(conflict.port);

          return (
            <div
              key={`${conflict.port}-${conflict.liveOwner.pid}-${index}`}
              data-testid={`port-conflict-item-${conflict.port}`}
              data-pid4={isPid4 ? 'true' : 'false'}
              className="rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3 shadow-[var(--shadow-card)]"
            >
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="min-w-0 flex-1 space-y-2">
                  <div className="flex flex-wrap items-center gap-2">
                    <MonoChip emphasis="primary">:{conflict.port}</MonoChip>
                    <MonoChip>
                      {conflict.liveOwner.protocol.toUpperCase()} {conflict.liveOwner.localAddr}
                    </MonoChip>
                    {conflict.expectedOwnerId ? (
                      <Badge tone="info">{conflict.expectedOwnerId}</Badge>
                    ) : null}
                    {isPid4 ? (
                      <Badge tone="error" dot={false}>
                        ERR_PID4_SYSTEM_PROTECTED
                      </Badge>
                    ) : (
                      <Badge tone="warning">{t('portConflict.userProcessTitle')}</Badge>
                    )}
                  </div>

                  <p className="text-[13px] leading-5 font-semibold text-primary">
                    {isPid4
                      ? t('portConflict.pid4Title')
                      : `${conflict.liveOwner.processName} (PID ${conflict.liveOwner.pid})`}
                  </p>

                  {isPid4 ? (
                    <div className="space-y-2">
                      <p
                        id={pid4ReasonId}
                        className="flex items-start gap-1.5 text-xs leading-4 text-primary"
                      >
                        <ShieldAlert
                          className="mt-0.5 h-3.5 w-3.5 shrink-0 text-error-text"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                        <span>{t('portConflict.pid4Reason')}</span>
                      </p>

                      {conflict.liveOwner.httpSysSuspects.length > 0 ? (
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="text-xs font-medium text-muted">
                            {t('portConflict.suspectsLabel')}:
                          </span>
                          {conflict.liveOwner.httpSysSuspects.map((suspect) => (
                            <Badge key={suspect} tone="warning" dot={false}>
                              <bdi dir="ltr">{suspect}</bdi>
                            </Badge>
                          ))}
                        </div>
                      ) : null}
                    </div>
                  ) : (
                    <dl className="grid grid-cols-1 gap-x-4 gap-y-1 text-xs sm:grid-cols-2">
                      <div className="flex items-center gap-1.5">
                        <dt className="font-medium text-muted">
                          {t('portConflict.processLabel')}:
                        </dt>
                        <dd className="font-mono-ops text-primary">
                          <bdi dir="ltr">{conflict.liveOwner.processName}</bdi>
                        </dd>
                      </div>
                      <div className="flex items-center gap-1.5">
                        <dt className="font-medium text-muted">{t('portConflict.pidLabel')}:</dt>
                        <dd className="font-mono-ops text-primary">
                          <bdi dir="ltr">{conflict.liveOwner.pid}</bdi>
                        </dd>
                      </div>
                      {conflict.liveOwner.exePath ? (
                        <div className="flex min-w-0 items-center gap-1.5 sm:col-span-2">
                          <dt className="shrink-0 font-medium text-muted">
                            {t('portConflict.exePathLabel')}:
                          </dt>
                          <dd className="font-mono-ops truncate text-primary">
                            <bdi dir="ltr">{conflict.liveOwner.exePath}</bdi>
                          </dd>
                        </div>
                      ) : null}
                      <div className="flex items-center gap-1.5 sm:col-span-2">
                        <dt className="font-medium text-muted">
                          {t('portConflict.startTimeLabel')}:
                        </dt>
                        <dd className="font-mono-ops text-primary">
                          <bdi dir="ltr">{conflict.liveOwner.startTimeNs}</bdi>
                        </dd>
                      </div>
                    </dl>
                  )}

                  {conflict.remediationHint ? (
                    <p className="text-xs leading-4 text-muted">{conflict.remediationHint}</p>
                  ) : null}
                </div>

                <div className="flex flex-wrap items-center gap-2">
                  {isPid4 ? (
                    <>
                      <Button
                        variant="destructive"
                        size="sm"
                        disabled
                        aria-describedby={pid4ReasonId}
                        title={t('portConflict.pid4Reason')}
                        data-testid={`kill-pid-btn-${conflict.port}`}
                      >
                        <Skull className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('portConflict.killPid')}</span>
                      </Button>

                      {onShiftPorts ? (
                        <Button
                          variant="primary"
                          size="sm"
                          disabled={isBusy}
                          onClick={() => onShiftPorts(conflict, targetShiftPort)}
                          data-testid={`shift-port-btn-${conflict.port}`}
                        >
                          <ArrowRightLeft
                            className="h-3.5 w-3.5"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          <span>
                            {conflict.port === 80 || conflict.port === 443
                              ? t('portConflict.shiftPorts')
                              : `${t('portConflict.shiftSinglePort')} :${targetShiftPort}`}
                          </span>
                        </Button>
                      ) : null}

                      {onInspectHelper ? (
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={isBusy}
                          onClick={() => onInspectHelper(conflict)}
                          data-testid={`inspect-helper-btn-${conflict.port}`}
                        >
                          <ShieldCheck
                            className="h-3.5 w-3.5"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          <span>{t('portConflict.inspectHelper')}</span>
                        </Button>
                      ) : null}
                    </>
                  ) : (
                    <>
                      {onTerminateUserProcess ? (
                        <Button
                          variant="destructive"
                          size="sm"
                          disabled={isBusy}
                          onClick={() => onTerminateUserProcess(conflict)}
                          data-testid={`kill-pid-btn-${conflict.port}`}
                        >
                          <Skull className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                          <span>{t('portConflict.terminateVerifiedPid')}</span>
                        </Button>
                      ) : null}
                      {onShiftPorts ? (
                        <Button
                          variant="outline"
                          size="sm"
                          disabled={isBusy}
                          onClick={() => onShiftPorts(conflict, targetShiftPort)}
                          data-testid={`shift-port-btn-${conflict.port}`}
                        >
                          <ArrowRightLeft
                            className="h-3.5 w-3.5"
                            strokeWidth={1.5}
                            aria-hidden="true"
                          />
                          <span>
                            {conflict.port === 80 || conflict.port === 443
                              ? t('portConflict.shiftPorts')
                              : `${t('portConflict.shiftSinglePort')} :${targetShiftPort}`}
                          </span>
                        </Button>
                      ) : null}
                    </>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}
