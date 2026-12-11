import { useCallback, useEffect, useState } from 'react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { TypedConfirmModal } from '@/components/ui/TypedConfirmModal';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { PortConflictBanner } from '@/features/services/PortConflictBanner';
import { isTauriRuntime } from '@/lib/ipc';
import { getHelperStatus } from '@/lib/phase1Ipc';
import {
  diagnoseServiceConflicts,
  getPreviewPortConflictsSync,
  startService,
  type PortConflictDiagnosis,
} from '@/lib/phase2Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

interface ServiceFixture {
  id: string;
  name: string;
  version: string;
  vendor: VendorKey;
  port: string;
  ram: string;
}

interface SiteFixture {
  domain: string;
  framework: string;
  vendor: VendorKey;
  runtime: string;
  path: string;
  metrics: string;
}

const CORE_SERVICES: ServiceFixture[] = [
  { id: 'nginx', name: 'Nginx', version: '1.27.4', vendor: 'nginx', port: ':80 / :443', ram: '14 MB' },
  { id: 'php', name: 'PHP-FPM', version: '8.4.5 NTS', vendor: 'php', port: ':9500', ram: '38 MB' },
  { id: 'mysql', name: 'MySQL', version: '8.4.3', vendor: 'mysql', port: ':3306', ram: '162 MB' },
  { id: 'mariadb', name: 'MariaDB', version: '11.4.4 LTS', vendor: 'mariadb', port: ':3307', ram: '118 MB' },
  { id: 'redis', name: 'Redis', version: '7.4.2', vendor: 'redis', port: ':6379', ram: '9 MB' },
  { id: 'mailpit', name: 'Mailpit', version: '1.22.3', vendor: 'mailpit', port: ':1025 / :8025', ram: '11 MB' },
];

const CORE_SITES: SiteFixture[] = [
  {
    domain: 'https://shop.test',
    framework: 'Laravel 12',
    vendor: 'laravel',
    runtime: 'PHP 8.4.5',
    path: 'C:\\Users\\dev\\Sites\\shop',
    metrics: '43 MB · 0.2% CPU',
  },
  {
    domain: 'https://docs.test',
    framework: 'Next.js 15',
    vendor: 'nextjs',
    runtime: 'Node 22.14 · :3001',
    path: 'C:\\Users\\dev\\Sites\\docs',
    metrics: '76 MB · 0.4% CPU',
  },
  {
    domain: 'https://storefront.test',
    framework: 'React + Vite',
    vendor: 'vite',
    runtime: 'Node 22.14 · :5173',
    path: 'C:\\Users\\dev\\Sites\\storefront',
    metrics: '51 MB · 0.1% CPU',
  },
  {
    domain: 'https://portal.test',
    framework: 'WordPress',
    vendor: 'wordpress',
    runtime: 'PHP 8.3.16',
    path: 'C:\\Users\\dev\\Sites\\portal',
    metrics: '29 MB · 0.1% CPU',
  },
];

export function DashboardPreview() {
  const { t } = useI18n();
  const masterPowerOn = useAppStore((s) => s.masterPowerOn);
  const addToast = useAppStore((s) => s.addToast);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [conflicts, setConflicts] = useState<PortConflictDiagnosis[]>(() =>
    isTauriRuntime() ? [] : getPreviewPortConflictsSync(),
  );
  const [conflictsDismissed, setConflictsDismissed] = useState(false);
  const [shiftingPorts, setShiftingPorts] = useState(false);

  const loadConflicts = useCallback(async () => {
    const res = await diagnoseServiceConflicts();
    if (res.ok) {
      setConflicts(res.data);
    }
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) {
      return;
    }
    void loadConflicts();
  }, [loadConflicts]);

  const handleShiftPorts = async (
    conflict: PortConflictDiagnosis,
    targetPort: number,
  ) => {
    setShiftingPorts(true);
    const serviceId = conflict.expectedOwnerId ?? 'nginx';
    const res = await startService({
      serviceId,
      version: serviceId === 'nginx' ? '1.27.4' : 'default',
      portOverride: targetPort,
    });
    setShiftingPorts(false);
    if (res.ok) {
      addToast({
        tone: 'success',
        title: t('portConflict.shiftedToastTitle'),
        description: t('portConflict.shiftedToastDesc', {
          service: serviceId,
          ports: targetPort === 8080 ? ':8080 / :8443' : `:${targetPort}`,
        }),
      });
      await loadConflicts();
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  const handleInspectHelper = async () => {
    const res = await getHelperStatus();
    if (res.ok) {
      addToast({
        tone: 'success',
        title: t('portConflict.helperInspectedTitle'),
        description: `${res.data.modeSummary} (${res.data.pipeName})`,
      });
    }
  };

  return (
    <div className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4">
      {!isTauriRuntime() ? (
        <AlertBanner
          tone="info"
          title={t('routes.phaseBadge')}
          description={t('routes.previewNotice')}
        />
      ) : null}

      {!conflictsDismissed && conflicts.length > 0 ? (
        <PortConflictBanner
          conflicts={conflicts}
          onShiftPorts={(conflict, targetPort) => {
            void handleShiftPorts(conflict, targetPort);
          }}
          onInspectHelper={() => {
            void handleInspectHelper();
          }}
          onRefresh={() => {
            void loadConflicts();
          }}
          onDismiss={() => setConflictsDismissed(true)}
          isBusy={shiftingPorts}
        />
      ) : null}

      {/* Interactive Stack Topology Card (strictly the ONLY dot-grid surface) */}
      <section className="myenv-topology-grid rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-[15px] leading-[22px] font-semibold tracking-[-0.01em] text-primary">
              {t('dashboard.topologyTitle')}
            </h2>
            <p className="text-xs leading-4 text-muted">
              {t('dashboard.topologySubtitle')}
            </p>
          </div>
          <Badge tone={masterPowerOn ? 'running' : 'neutral'}>
            {masterPowerOn
              ? t('dashboard.statusRunning')
              : t('dashboard.statusStopped')}
          </Badge>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3">
          {CORE_SERVICES.map((svc) => (
            <div
              key={svc.id}
              className="flex items-center justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3 shadow-[var(--shadow-card)]"
            >
              <div className="flex min-w-0 items-center gap-3">
                <VendorTile vendor={svc.vendor} size={32} />
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-[13px] font-semibold text-primary">
                      {svc.name}
                    </span>
                    <MonoChip>{svc.version}</MonoChip>
                  </div>
                  <div className="mt-1 flex items-center gap-2">
                    <MonoChip>{svc.port}</MonoChip>
                    <span className="font-mono-ops text-xs text-muted">
                      <bdi dir="ltr">{svc.ram}</bdi>
                    </span>
                  </div>
                </div>
              </div>
              <Badge tone={masterPowerOn ? 'running' : 'neutral'}>
                {masterPowerOn
                  ? t('dashboard.statusRunning')
                  : t('dashboard.statusStopped')}
              </Badge>
            </div>
          ))}
        </div>
      </section>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
        {/* Sites preview */}
        <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] lg:col-span-7">
          <div className="mb-3 flex items-center justify-between gap-2">
            <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
              {t('dashboard.activeSites')}
            </h2>
            <Badge tone="info">{CORE_SITES.length} .test</Badge>
          </div>

          <div className="divide-y divide-border-subtle">
            {CORE_SITES.map((site) => (
              <div
                key={site.domain}
                className="flex flex-wrap items-center justify-between gap-3 py-2.5"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <VendorTile vendor={site.vendor} size={32} />
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-[13px] font-semibold text-brand-text">
                        <bdi dir="ltr">{site.domain}</bdi>
                      </span>
                      <MonoChip>{site.runtime}</MonoChip>
                    </div>
                    <p className="font-mono-ops mt-0.5 truncate text-xs text-muted">
                      <bdi dir="ltr">{site.path}</bdi>
                    </p>
                  </div>
                </div>
                <span className="font-mono-ops text-xs text-muted">
                  <bdi dir="ltr">{site.metrics}</bdi>
                </span>
              </div>
            ))}
          </div>
        </section>

        {/* Hybrid Dark Code Well + Phase 0 interactive verification controls */}
        <div className="flex flex-col gap-4 lg:col-span-5">
          <CodeWellDark
            title={t('dashboard.hybridLogTitle')}
            headerRight={<Badge tone="running">Channel 40ms</Badge>}
          >
            <div className="space-y-1">
              <div>
                <bdi dir="ltr">[06:00:12] nginx:1.27.4 listening on 127.0.0.1:80, :443</bdi>
              </div>
              <div>
                <bdi dir="ltr">[06:00:12] php-cgi:8.4.5 pool ready (9500-9507)</bdi>
              </div>
              <div>
                <bdi dir="ltr">[06:00:13] mysql:8.4.3 (:3306) + mariadb:11.4.4 (:3307) healthy</bdi>
              </div>
              <div>
                <bdi dir="ltr">[06:00:13] mcp:streamable-http bound 127.0.0.1:7685 (fail-closed 30s)</bdi>
              </div>
            </div>
          </CodeWellDark>

          <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
            <h2 className="mb-3 text-[15px] leading-[22px] font-semibold text-primary">
              {t('dashboard.demoControlsTitle')}
            </h2>
            <div className="flex flex-wrap items-center gap-2">
              <Button
                variant="primary"
                size="sm"
                onClick={() =>
                  addToast({
                    tone: 'undo',
                    title: t('toast.stackStoppedTitle'),
                    description: t('toast.stackStoppedDesc', {
                      group: 'Laravel Core',
                    }),
                    durationMs: 8000,
                    onUndo: () => {
                      addToast({
                        tone: 'success',
                        title: t('toast.stackRestoredTitle'),
                        description: t('toast.stackRestoredDesc', {
                          group: 'Laravel Core',
                        }),
                      });
                    },
                  })
                }
              >
                {t('dashboard.demoUndoBtn')}
              </Button>

              <Button
                variant="destructive"
                size="sm"
                onClick={() => setConfirmOpen(true)}
              >
                {t('dashboard.demoConfirmBtn')}
              </Button>
            </div>
          </section>
        </div>
      </div>

      <TypedConfirmModal
        open={confirmOpen}
        onClose={() => setConfirmOpen(false)}
        onConfirm={() =>
          addToast({
            tone: 'success',
            title: t('dashboard.demoConfirmTitle'),
            description: 'Confirmed with exact token match.',
          })
        }
        title={t('dashboard.demoConfirmTitle')}
        description={t('dashboard.demoConfirmDesc')}
        expectedToken="shop_local"
        confirmLabel={t('dashboard.demoConfirmAction')}
      />
    </div>
  );
}
