import { useCallback, useEffect, useState } from 'react';
import { ExternalLink, Power, ShieldAlert, ShieldCheck, Square } from 'lucide-react';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import {
  dashboardStopAll,
  startupGroupsStart,
  startupGroupsStop,
  trayGetState,
  trayQuitApp,
  trayShowMainWindow,
  type TrayStateSnapshot,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';

export function TrayPopover() {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<TrayStateSnapshot | null>(null);
  const [busy, setBusy] = useState(false);

  const loadTrayState = useCallback(async () => {
    const res = await trayGetState();
    if (res.ok) {
      setSnapshot(res.data);
    }
  }, []);

  useEffect(() => {
    void loadTrayState();
  }, [loadTrayState]);

  const handleToggleMaster = async (next: boolean) => {
    if (!snapshot) return;
    setBusy(true);
    const res = next
      ? await startupGroupsStart(snapshot.defaultGroupId)
      : await startupGroupsStop(snapshot.defaultGroupId);
    setBusy(false);
    if (res.ok) {
      await loadTrayState();
    }
  };

  const handleStopAll = async () => {
    setBusy(true);
    const res = await dashboardStopAll();
    setBusy(false);
    if (res.ok) {
      await loadTrayState();
    }
  };

  const handleOpenDashboard = () => {
    void trayShowMainWindow();
  };

  const handleQuit = () => {
    void trayQuitApp();
  };

  const runningCount = snapshot?.runningCount ?? 0;
  const totalCount = snapshot?.totalCount ?? 0;
  const masterPowerOn = snapshot?.masterPowerOn ?? false;
  const helperDegraded = snapshot?.helperStatus === 'degraded';

  return (
    <div
      data-testid="tray-popover"
      className="flex min-h-[480px] w-[320px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-surface text-primary shadow-[var(--shadow-overlay)]"
    >
      {/* Header: Active Startup Group + Sibling Master Power Switch */}
      <header className="flex items-center justify-between gap-2 border-b border-border-subtle bg-sidebar px-3.5 py-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            <span
              aria-hidden="true"
              className={[
                'h-2 w-2 shrink-0 rounded-full',
                masterPowerOn ? 'bg-running-dot' : 'bg-muted',
              ].join(' ')}
            />
            <h1 className="truncate text-[14px] leading-5 font-semibold text-primary">
              {snapshot?.defaultGroupName ?? t('tray.title')}
            </h1>
          </div>
          <div className="mt-1 flex flex-wrap items-center gap-1.5 text-xs text-muted">
            <span className="font-mono-ops">
              <bdi dir="ltr">
                {runningCount}/{totalCount}
              </bdi>
            </span>
            <span aria-hidden="true">·</span>
            <span>{t('tray.activeSites', { count: snapshot?.activeSitesCount ?? 0 })}</span>
          </div>
        </div>

        <Switch
          checked={masterPowerOn}
          disabled={busy || !snapshot}
          onCheckedChange={(next) => {
            void handleToggleMaster(next);
          }}
          label={t('header.masterStackToggle')}
          data-testid="tray-master-switch"
        />
      </header>

      {/* Helper Status Strip */}
      <div className="flex items-center justify-between gap-2 border-b border-border-subtle bg-subtle px-3.5 py-2 text-xs text-muted">
        <span className="inline-flex items-center gap-1.5">
          {helperDegraded ? (
            <ShieldAlert
              className="h-3.5 w-3.5 text-error-text"
              strokeWidth={1.5}
              aria-hidden="true"
            />
          ) : (
            <ShieldCheck
              className="h-3.5 w-3.5 text-running-text"
              strokeWidth={1.5}
              aria-hidden="true"
            />
          )}
          <span>
            {snapshot?.helperStatus === 'uac_mode'
              ? t('health.uacMode')
              : helperDegraded
                ? t('health.degraded')
                : t('health.daemonActive')}
          </span>
        </span>
        <Badge tone={masterPowerOn ? 'running' : 'neutral'}>
          {masterPowerOn ? t('dashboard.statusRunning') : t('dashboard.statusStopped')}
        </Badge>
      </div>

      {/* Scrollable Compact Service List */}
      <div className="min-h-0 flex-1 overflow-y-auto px-3 py-2.5">
        <ul className="divide-y divide-border-subtle">
          {(snapshot?.services ?? []).map((svc) => (
            <li
              key={svc.id}
              data-testid={`tray-service-${svc.id}`}
              className="flex items-center justify-between gap-2 py-2 text-xs"
            >
              <div className="flex min-w-0 items-center gap-2">
                <span
                  aria-hidden="true"
                  className={[
                    'h-2 w-2 shrink-0 rounded-full',
                    svc.running ? 'bg-running-dot' : 'bg-muted',
                  ].join(' ')}
                />
                <div className="min-w-0">
                  <div className="truncate font-semibold text-primary">{svc.name}</div>
                  <div className="font-mono-ops text-xs text-muted">
                    <bdi dir="ltr">{svc.version}</bdi>
                  </div>
                </div>
              </div>
              <MonoChip>{svc.portSummary}</MonoChip>
            </li>
          ))}
        </ul>
      </div>

      {/* Primary Action + Anti Fat-Finger Destructive Footer (h >= 32px, gap >= 16px) */}
      <footer className="space-y-3 border-t border-border-subtle bg-sidebar p-3">
        <Button
          variant="primary"
          size="md"
          onClick={handleOpenDashboard}
          data-testid="tray-open-dashboard-btn"
          className="h-9 w-full"
        >
          <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          <span>{t('tray.openDashboard')}</span>
        </Button>

        <div data-testid="tray-footer-actions" className="flex items-center justify-between gap-4">
          <Button
            variant="destructive"
            size="md"
            disabled={busy || !masterPowerOn}
            onClick={() => {
              void handleStopAll();
            }}
            data-testid="tray-stop-all-btn"
            className="h-8 min-h-8 flex-1"
          >
            <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('tray.stopAll')}</span>
          </Button>

          <Button
            variant="outline"
            size="md"
            disabled={busy}
            onClick={handleQuit}
            data-testid="tray-quit-btn"
            className="h-8 min-h-8 flex-1"
          >
            <Power className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('tray.quit')}</span>
          </Button>
        </div>
      </footer>
    </div>
  );
}
