import { useCallback, useEffect, useId, useMemo, useRef, useState } from 'react';
import {
  ArrowRight,
  ExternalLink,
  Play,
  RefreshCw,
  RotateCw,
  Settings2,
  ShieldCheck,
  Square,
  X,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { PortConflictBanner } from '@/features/services/PortConflictBanner';
import { ServiceIcon } from '@/features/services/ServiceIcon';
import { isTauriRuntime } from '@/lib/ipc';
import { getHelperStatus } from '@/lib/phase1Ipc';
import {
  diagnoseServiceConflicts,
  getPreviewPortConflictsSync,
  restartService,
  startService,
  stopService,
  type PortConflictDiagnosis,
  type ServiceCategory,
} from '@/lib/phase2Ipc';
import {
  dashboardGetTopology,
  dashboardSwitchGlobalPhp,
  getPreviewDashboardTopologySync,
  syncPreviewDashboardServiceState,
  type DashboardServiceNode,
  type DashboardTopologySnapshot,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

function formatBytesMb(bytes: number): string {
  if (!bytes || bytes <= 0) return '0 MB';
  const mb = bytes / (1024 * 1024);
  return mb >= 100 ? `${Math.round(mb)} MB` : `${mb.toFixed(mb < 10 ? 1 : 0)} MB`;
}

function frameworkToVendor(framework: string): VendorKey {
  const key = framework.toLowerCase();
  if (key === 'laravel') return 'laravel';
  if (key === 'wordpress') return 'wordpress';
  if (key === 'nextjs') return 'nextjs';
  if (key === 'vite') return 'vite';
  if (key === 'node') return 'nodejs';
  if (key === 'php') return 'php';
  return 'nginx';
}

function webServerVendor(name: string): VendorKey {
  const lower = name.toLowerCase();
  if (lower.includes('apache')) return 'apache';
  if (lower.includes('caddy')) return 'caddy';
  return 'nginx';
}

function asServiceCategory(cat: string): ServiceCategory {
  const valid: ServiceCategory[] = [
    'web_server',
    'network',
    'language_runtime',
    'database',
    'cache_queue',
    'search_storage',
    'mail',
    'local_ai',
    'custom',
  ];
  return valid.includes(cat as ServiceCategory) ? (cat as ServiceCategory) : 'custom';
}

const PRIMARY_WEB_SERVERS = ['nginx', 'apache', 'caddy'] as const;

function isInstalledVersionString(version: string | null | undefined): version is string {
  const trimmed = version?.trim();
  if (!trimmed) return false;
  const lower = trimmed.toLowerCase();
  return lower !== 'not installed' && lower !== 'default';
}

function normalizeWebServerServiceId(
  activeWebServer: string | null | undefined,
  services: readonly DashboardServiceNode[],
): string {
  const raw = activeWebServer?.trim();
  if (!raw) return 'nginx';
  const lower = raw.toLowerCase();
  const matched = services.find(
    (s) => s.id.toLowerCase() === lower || s.name.toLowerCase() === lower,
  );
  if (matched) return matched.id;
  if (lower.includes('apache')) return 'apache';
  if (lower.includes('caddy')) return 'caddy';
  if (lower.includes('nginx')) return 'nginx';
  return lower;
}

function resolveInstalledServiceVersion(
  svc: DashboardServiceNode | undefined,
  fallbackVersion?: string | null,
): string | null {
  if (svc) {
    if (svc.installedVersions.length === 0) {
      return null;
    }
    if (
      isInstalledVersionString(svc.version) &&
      svc.installedVersions.includes(svc.version)
    ) {
      return svc.version;
    }
    const firstValid = svc.installedVersions.find((v) => isInstalledVersionString(v));
    return firstValid ?? null;
  }
  return isInstalledVersionString(fallbackVersion) ? fallbackVersion.trim() : null;
}

export function resolveDashboardConflictTarget(
  expectedOwnerId: string | null | undefined,
  topology: DashboardTopologySnapshot | null,
): {
  serviceId: string;
  service: DashboardServiceNode | undefined;
  version: string | null;
} {
  const normalizedOwner = expectedOwnerId?.trim() || null;
  const services = topology?.services ?? [];
  const isWebServerAlias =
    normalizedOwner === null ||
    normalizedOwner === 'web_server' ||
    normalizedOwner === 'web_server_primary' ||
    normalizedOwner.startsWith('web_server');

  if (!isWebServerAlias) {
    const targetSvc = services.find((item) => item.id === normalizedOwner);
    return {
      serviceId: targetSvc?.id ?? normalizedOwner,
      service: targetSvc,
      version: resolveInstalledServiceVersion(targetSvc),
    };
  }

  const preferredWebId = normalizeWebServerServiceId(topology?.activeWebServer, services);
  const preferredSvc = services.find((item) => item.id === preferredWebId);
  let targetSvc = preferredSvc;

  if (!targetSvc || targetSvc.installedVersions.length === 0) {
    const primaryWebServices = PRIMARY_WEB_SERVERS.map((id) =>
      services.find((item) => item.id === id),
    ).filter((item): item is DashboardServiceNode => item !== undefined);

    targetSvc =
      primaryWebServices.find((svc) => svc.running && svc.installedVersions.length > 0) ??
      primaryWebServices.find((svc) => svc.installedVersions.length > 0) ??
      preferredSvc ??
      primaryWebServices[0];
  }

  const serviceId = targetSvc?.id ?? preferredWebId;
  const fallbackWebVersion =
    !targetSvc && serviceId === preferredWebId ? topology?.activeWebServerVersion : null;
  const version = resolveInstalledServiceVersion(targetSvc, fallbackWebVersion);

  return { serviceId, service: targetSvc, version };
}

export function DashboardPage() {
  const { t } = useI18n();
  const phpSelectId = useId();
  const tableCaptionId = useId();
  const drawerTitleId = useId();

  const stackRevision = useAppStore((s) => s.stackRevision);
  const addToast = useAppStore((s) => s.addToast);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const openSiteDetail = useAppStore((s) => s.openSiteDetail);
  const syncFromTopology = useAppStore((s) => s.syncFromTopology);

  const [topology, setTopology] = useState<DashboardTopologySnapshot | null>(() =>
    isTauriRuntime() ? null : getPreviewDashboardTopologySync(),
  );
  const [loading, setLoading] = useState<boolean>(() => isTauriRuntime());
  const [loadError, setLoadError] = useState<string | null>(null);
  const [conflicts, setConflicts] = useState<PortConflictDiagnosis[]>(() =>
    isTauriRuntime() ? [] : getPreviewPortConflictsSync(),
  );
  const [conflictsDismissed, setConflictsDismissed] = useState(false);
  const [shiftingPorts, setShiftingPorts] = useState(false);
  const [switchingPhp, setSwitchingPhp] = useState(false);
  const [busyServiceId, setBusyServiceId] = useState<string | null>(null);

  const [selectedServiceId, setSelectedServiceId] = useState<string | null>(
    () => (isTauriRuntime() ? null : getPreviewDashboardTopologySync().services[0]?.id ?? null),
  );
  const [isNarrowLayout, setIsNarrowLayout] = useState<boolean>(
    () => typeof window !== 'undefined' && window.innerWidth < 1080,
  );
  const [drawerOpen, setDrawerOpen] = useState(false);
  const drawerCloseBtnRef = useRef<HTMLButtonElement | null>(null);
  const lastTriggerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onResize = () => {
      const narrow = window.innerWidth < 1080;
      setIsNarrowLayout(narrow);
      if (!narrow) {
        setDrawerOpen(false);
      }
    };
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  // Manage Esc dismissal and focus restoration for the narrow slide-over inspector drawer
  useEffect(() => {
    if (!drawerOpen || !isNarrowLayout) return;
    drawerCloseBtnRef.current?.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        setDrawerOpen(false);
      }
    };
    document.addEventListener('keydown', onKeyDown, true);
    return () => {
      document.removeEventListener('keydown', onKeyDown, true);
      lastTriggerRef.current?.focus?.();
    };
  }, [drawerOpen, isNarrowLayout]);

  const loadTopology = useCallback(
    async (syncStore = true) => {
      setLoadError(null);
      const res = await dashboardGetTopology();
      if (res.ok) {
        setTopology(res.data);
        setSelectedServiceId((prev) =>
          prev && res.data.services.some((s) => s.id === prev)
            ? prev
            : (res.data.services[0]?.id ?? null),
        );
        if (syncStore) {
          syncFromTopology(res.data);
        }
      } else {
        setLoadError(`${res.error.code}: ${res.error.message}`);
      }
      setLoading(false);
    },
    [syncFromTopology],
  );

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
    void loadTopology(true);
    void loadConflicts();
  }, [loadTopology, loadConflicts]);

  // Refresh topology whenever PageHeader / StartupGroups mutates stack state
  useEffect(() => {
    if (stackRevision === 0) return;
    void loadTopology(false);
  }, [stackRevision, loadTopology]);

  const selectedService: DashboardServiceNode | null = useMemo(() => {
    if (!topology) return null;
    return (
      topology.services.find((s) => s.id === selectedServiceId) ??
      topology.services[0] ??
      null
    );
  }, [topology, selectedServiceId]);

  const nodeSitesCount = useMemo(
    () =>
      topology?.sites.filter((s) => s.siteType === 'node' || Boolean(s.devPort)).length ??
      0,
    [topology],
  );

  const handleSelectService = (serviceId: string, triggerEl?: HTMLElement | null) => {
    setSelectedServiceId(serviceId);
    if (isNarrowLayout) {
      lastTriggerRef.current =
        triggerEl ??
        (document.activeElement instanceof HTMLElement ? document.activeElement : null);
      setDrawerOpen(true);
    }
  };

  const handleSwitchGlobalPhp = async (nextVersion: string) => {
    setSwitchingPhp(true);
    const res = await dashboardSwitchGlobalPhp(nextVersion);
    setSwitchingPhp(false);
    if (res.ok) {
      setTopology(res.data.topology);
      syncFromTopology(res.data.topology);
      addToast({
        tone: 'success',
        title: t('dashboard.globalPhpSwitchedTitle'),
        description: res.data.message,
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  const handleServiceAction = async (
    svc: DashboardServiceNode,
    action: 'start' | 'stop' | 'restart',
  ) => {
    const resolvedVersion = resolveInstalledServiceVersion(svc);
    if (action !== 'stop' && !resolvedVersion) {
      addToast({
        tone: 'error',
        title: svc.name,
        description: t('services.badges.notInstalled'),
      });
      return;
    }

    setBusyServiceId(svc.id);
    const res =
      action === 'start'
        ? await startService({ serviceId: svc.id, version: resolvedVersion! })
        : action === 'stop'
          ? await stopService({ serviceId: svc.id, version: resolvedVersion ?? undefined })
          : await restartService({ serviceId: svc.id, version: resolvedVersion! });
    setBusyServiceId(null);

    if (res.ok) {
      if (!isTauriRuntime()) {
        syncPreviewDashboardServiceState(svc.id, {
          running: res.data.runtimeState === 'running',
          pid: res.data.pid ?? null,
          version: res.data.version,
          ports: res.data.boundPorts,
        });
      }
      await loadTopology(true);
      addToast({
        tone: 'success',
        title: resolvedVersion ? `${svc.name} ${resolvedVersion}` : svc.name,
        description: res.data.message,
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  const handleShiftPorts = async (
    conflict: PortConflictDiagnosis,
    targetPort: number,
  ) => {
    const {
      serviceId,
      service: targetService,
      version,
    } = resolveDashboardConflictTarget(conflict.expectedOwnerId, topology);

    if (!version) {
      addToast({
        tone: 'error',
        title: targetService?.name ?? serviceId,
        description: t('services.badges.notInstalled'),
      });
      return;
    }

    setShiftingPorts(true);
    const res = await startService({
      serviceId,
      version,
      portOverride: targetPort,
    });
    setShiftingPorts(false);
    if (res.ok) {
      if (!isTauriRuntime()) {
        syncPreviewDashboardServiceState(serviceId, {
          running: true,
          pid: res.data.pid ?? null,
          version: res.data.version,
          ports: res.data.boundPorts,
        });
      }
      addToast({
        tone: 'success',
        title: t('portConflict.shiftedToastTitle'),
        description: t('portConflict.shiftedToastDesc', {
          service: targetService?.name ?? serviceId,
          ports:
            targetPort === 8080 || targetPort === 8443
              ? ':8080 / :8443'
              : `:${targetPort}`,
        }),
      });
      await Promise.all([loadConflicts(), loadTopology(true)]);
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

  const renderInspectorContent = (service: DashboardServiceNode | null) => {
    if (!service) {
      return (
        <p className="text-xs leading-5 text-muted">{t('dashboard.inspectorEmpty')}</p>
      );
    }

    const isInstalled = service.installedVersions.length > 0;
    const versionLabel = isInstalled ? service.version : t('services.badges.notInstalled');

    return (
      <div className="space-y-4" data-testid="dashboard-service-inspector">
        <div className="flex items-start justify-between gap-3">
          <div className="flex min-w-0 items-center gap-3">
            <ServiceIcon
              serviceId={service.id}
              name={service.name}
              category={asServiceCategory(service.category)}
              size={32}
            />
            <div className="min-w-0">
              <h3 className="truncate text-[14px] leading-5 font-semibold text-primary">
                {service.name}
              </h3>
              <div className="mt-1 flex flex-wrap items-center gap-1.5">
                <MonoChip>{versionLabel}</MonoChip>
                <Badge tone={service.running ? 'running' : 'neutral'}>
                  {service.running
                    ? t('dashboard.statusRunning')
                    : t('dashboard.statusStopped')}
                </Badge>
              </div>
            </div>
          </div>
        </div>

        <dl className="grid grid-cols-2 gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs">
          <div>
            <dt className="text-muted">{t('dashboard.inspectorPid')}</dt>
            <dd className="font-mono-ops mt-0.5 font-medium text-primary">
              <bdi dir="ltr">{service.pid ?? '—'}</bdi>
            </dd>
          </div>
          <div>
            <dt className="text-muted">{t('dashboard.inspectorPorts')}</dt>
            <dd className="font-mono-ops mt-0.5 font-medium text-primary">
              <bdi dir="ltr">
                {service.ports.length > 0
                  ? service.ports.map((p) => `:${p}`).join(', ')
                  : '—'}
              </bdi>
            </dd>
          </div>
          <div>
            <dt className="text-muted">{t('dashboard.inspectorMemory')}</dt>
            <dd className="font-mono-ops mt-0.5 font-medium text-primary">
              <bdi dir="ltr">{formatBytesMb(service.memoryBytes)}</bdi>
            </dd>
          </div>
          <div>
            <dt className="text-muted">{t('dashboard.inspectorCpu')}</dt>
            <dd className="font-mono-ops mt-0.5 font-medium text-primary">
              <bdi dir="ltr">{service.cpuPercent.toFixed(1)}%</bdi>
            </dd>
          </div>
        </dl>

        <div className="space-y-1.5">
          <div className="text-xs font-medium text-muted">
            {t('dashboard.inspectorConfigPath')}
          </div>
          <div className="font-mono-ops break-all rounded-[var(--radius-control)] border border-border-subtle bg-subtle px-2.5 py-2 text-xs text-primary">
            <bdi dir="ltr">{service.configPath}</bdi>
          </div>
        </div>

        <div className="flex items-center justify-between gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-surface px-3 py-2 text-xs">
          <span className="inline-flex items-center gap-1.5 font-medium text-primary">
            <ShieldCheck
              className={
                service.dataDirProtected
                  ? 'h-4 w-4 text-running-text'
                  : 'h-4 w-4 text-muted'
              }
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <span>{t('dashboard.inspectorDataDir')}</span>
          </span>
          <Badge tone={service.dataDirProtected ? 'running' : 'neutral'} dot={false}>
            {service.dataDirProtected
              ? t('dashboard.inspectorDataDirProtected')
              : t('dashboard.inspectorDataDirStandard')}
          </Badge>
        </div>

        <div className="flex flex-wrap items-center gap-2 pt-1">
          {service.running ? (
            <>
              <Button
                variant="outline"
                size="sm"
                disabled={busyServiceId === service.id || !isInstalled}
                title={!isInstalled ? t('services.badges.notInstalled') : undefined}
                onClick={() => {
                  void handleServiceAction(service, 'restart');
                }}
              >
                <RotateCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('services.actions.restart')}</span>
              </Button>
              <Button
                variant="destructive"
                size="sm"
                disabled={busyServiceId === service.id}
                onClick={() => {
                  void handleServiceAction(service, 'stop');
                }}
              >
                <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('services.actions.stop')}</span>
              </Button>
            </>
          ) : (
            <Button
              variant="primary"
              size="sm"
              disabled={busyServiceId === service.id || !isInstalled}
              title={!isInstalled ? t('services.badges.notInstalled') : undefined}
              onClick={() => {
                void handleServiceAction(service, 'start');
              }}
            >
              <Play className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('services.actions.start')}</span>
            </Button>
          )}

          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setDrawerOpen(false);
              setActiveRoute('services');
            }}
          >
            <Settings2 className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('dashboard.openConfigEditor')}</span>
          </Button>
        </div>
      </div>
    );
  };

  if (loading && !topology) {
    return (
      <div
        className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
        aria-busy="true"
      >
        <div className="h-44 animate-pulse rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4">
          <div className="h-5 w-48 rounded bg-subtle" />
          <div className="mt-4 grid grid-cols-1 gap-3 md:grid-cols-3">
            <div className="h-24 rounded-[var(--radius-control)] bg-subtle" />
            <div className="h-24 rounded-[var(--radius-control)] bg-subtle" />
            <div className="h-24 rounded-[var(--radius-control)] bg-subtle" />
          </div>
        </div>
        <p className="text-xs text-muted">{t('dashboard.loadingTopology')}</p>
      </div>
    );
  }

  return (
    <div
      data-testid="dashboard-page"
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
    >
      {loadError ? (
        <AlertBanner
          tone="error"
          title={t('dashboard.errorLoadTitle')}
          description={loadError}
          action={
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setLoading(true);
                void loadTopology(true);
              }}
            >
              {t('dashboard.retry')}
            </Button>
          }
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

      {topology ? (
        <>
          {/* Interactive Stack Topology Card — STRICTLY the sole .myenv-topology-grid surface */}
          <section
            data-testid="stack-topology-card"
            className="myenv-topology-grid rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
          >
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-[15px] leading-[22px] font-semibold tracking-[-0.01em] text-primary">
                  {t('dashboard.topologyTitle')}
                </h2>
                <p className="text-xs leading-4 text-muted">
                  {t('dashboard.topologySubtitle')}
                </p>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <MonoChip>
                  {t('dashboard.allocatedPorts', {
                    count: topology.allocatedPortsCount,
                  })}
                </MonoChip>
                <Badge tone={topology.masterPowerOn ? 'running' : 'neutral'}>
                  {topology.masterPowerOn
                    ? `${topology.runningServicesCount}/${topology.totalServicesCount} ${t('dashboard.statusRunning')}`
                    : t('dashboard.statusStopped')}
                </Badge>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    void loadTopology(true);
                  }}
                >
                  <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('dashboard.refreshTopology')}</span>
                </Button>
              </div>
            </div>

            {/* Visual Flow: Web Server -> PHP Runtime (with Global Switcher) -> Node.js Dev Servers */}
            <div className="grid grid-cols-1 items-stretch gap-3 lg:grid-cols-[minmax(0,1fr)_auto_minmax(0,1.25fr)_auto_minmax(0,1fr)]">
              {/* Node 1: Active Web Server */}
              <div className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3 shadow-[var(--shadow-card)]">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <VendorTile
                      vendor={webServerVendor(topology.activeWebServer)}
                      size={32}
                    />
                    <div className="min-w-0">
                      <div className="text-xs font-medium text-muted">
                        {t('dashboard.webServerNode')}
                      </div>
                      <div className="truncate text-[13px] font-semibold text-primary">
                        {topology.activeWebServer}
                      </div>
                    </div>
                  </div>
                  <Badge tone={topology.webServerRunning ? 'running' : 'neutral'}>
                    {topology.webServerRunning
                      ? t('dashboard.statusRunning')
                      : t('dashboard.statusStopped')}
                  </Badge>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <MonoChip>{topology.activeWebServerVersion}</MonoChip>
                  <MonoChip>:80 / :443</MonoChip>
                  <Badge tone="info" dot={false}>
                    {topology.sites.filter((s) => s.enabled).length} .test
                  </Badge>
                </div>
              </div>

              <div
                aria-hidden="true"
                className="hidden items-center justify-center text-muted lg:flex"
              >
                <ArrowRight className="rtl-mirror h-4 w-4 rtl:rotate-180" strokeWidth={1.5} />
              </div>

              {/* Node 2: PHP Runtime + Inline Global PHP Switcher */}
              <div className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-brand-border bg-surface p-3 shadow-[var(--shadow-card)]">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <VendorTile vendor="php" size={32} />
                    <div className="min-w-0">
                      <div className="text-xs font-medium text-muted">
                        {t('dashboard.phpRuntimeNode')}
                      </div>
                      <div className="flex flex-wrap items-center gap-1.5">
                        <MonoChip emphasis="primary">
                          {t('dashboard.fastcgiBand', { port: topology.phpFastcgiPort })}
                        </MonoChip>
                        <MonoChip>
                          {t('dashboard.xdebugBand', { port: topology.phpXdebugPort })}
                        </MonoChip>
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <label htmlFor={phpSelectId} className="sr-only">
                      {t('dashboard.globalPhpLabel')}
                    </label>
                    <select
                      id={phpSelectId}
                      data-testid="global-php-select"
                      value={topology.globalPhpVersion}
                      disabled={switchingPhp}
                      onChange={(event) => {
                        void handleSwitchGlobalPhp(event.target.value);
                      }}
                      className="font-mono-ops h-7 rounded-[var(--radius-control)] border border-border-strong bg-elevated px-2 text-xs font-medium text-primary focus:border-brand-accent"
                    >
                      {topology.availablePhpVersions.map((ver) => (
                        <option key={ver} value={ver}>
                          PHP {ver}
                        </option>
                      ))}
                    </select>
                  </div>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  {Object.entries(topology.frameworkBreakdown).map(([fw, count]) => (
                    <MonoChip key={fw}>
                      {fw}: {count}
                    </MonoChip>
                  ))}
                </div>
              </div>

              <div
                aria-hidden="true"
                className="hidden items-center justify-center text-muted lg:flex"
              >
                <ArrowRight className="rtl-mirror h-4 w-4 rtl:rotate-180" strokeWidth={1.5} />
              </div>

              {/* Node 3: Node.js Dev Servers */}
              <div className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-surface p-3 shadow-[var(--shadow-card)]">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <VendorTile vendor="nodejs" size={32} />
                    <div className="min-w-0">
                      <div className="text-xs font-medium text-muted">
                        {t('dashboard.nodeRuntimeNode')}
                      </div>
                      <div className="truncate text-[13px] font-semibold text-primary">
                        Node.js
                      </div>
                    </div>
                  </div>
                  <MonoChip emphasis="primary">{topology.activeNodeVersion}</MonoChip>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <Badge tone="info" dot={false}>
                    {nodeSitesCount} dev servers
                  </Badge>
                  {topology.sites
                    .filter((s) => Boolean(s.devPort))
                    .slice(0, 3)
                    .map((s) => (
                      <MonoChip key={s.id}>:{s.devPort}</MonoChip>
                    ))}
                </div>
              </div>
            </div>

            {/* Secondary Runtimes Strip */}
            <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-border-subtle pt-3">
              <span className="text-xs font-medium text-muted">
                {t('dashboard.secondaryRuntimes')}:
              </span>
              {topology.secondaryRuntimes.map((rt) => (
                <span
                  key={rt.id}
                  className="inline-flex items-center gap-1.5 rounded-[var(--radius-chip)] border border-border-subtle bg-surface px-2 py-0.5 text-xs"
                >
                  <span
                    aria-hidden="true"
                    className={[
                      'h-1.5 w-1.5 rounded-full',
                      rt.installed ? 'bg-running-dot' : 'bg-muted',
                    ].join(' ')}
                  />
                  <span className="font-medium text-primary">{rt.name}</span>
                  <span className="font-mono-ops text-muted">
                    <bdi dir="ltr">{rt.version}</bdi>
                  </span>
                </span>
              ))}
            </div>
          </section>

          {/* Master-Detail Services Table + Right Configuration & Runtime Inspector */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
            <section
              className={[
                'rounded-[var(--radius-card)] border border-border-subtle bg-surface shadow-[var(--shadow-card)]',
                isNarrowLayout ? 'lg:col-span-12' : 'lg:col-span-8',
              ].join(' ')}
            >
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle px-4 py-3">
                <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                  {t('dashboard.servicesTableTitle')}
                </h2>
                <MonoChip>{topology.activeGroupName}</MonoChip>
              </div>

              <div
                tabIndex={0}
                role="region"
                aria-labelledby={tableCaptionId}
                className="overflow-x-auto"
              >
                <table className="w-full border-collapse text-start text-[13px]">
                  <caption id={tableCaptionId} className="sr-only">
                    {t('dashboard.servicesTableCaption')}
                  </caption>
                  <thead>
                    <tr className="border-b border-border-subtle bg-subtle text-xs font-medium text-muted">
                      <th scope="col" className="px-4 py-2.5 text-start">
                        {t('dashboard.colService')}
                      </th>
                      <th scope="col" className="px-3 py-2.5 text-start">
                        {t('dashboard.colVersion')}
                      </th>
                      <th scope="col" className="px-3 py-2.5 text-start">
                        {t('dashboard.colPorts')}
                      </th>
                      <th scope="col" className="px-3 py-2.5 text-start">
                        {t('dashboard.colUsage')}
                      </th>
                      <th scope="col" className="px-4 py-2.5 text-end">
                        {t('dashboard.colActions')}
                      </th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border-subtle">
                    {topology.services.map((svc) => {
                      const isSelected = selectedService?.id === svc.id;
                      const isBusy = busyServiceId === svc.id;
                      const isInstalled = svc.installedVersions.length > 0;
                      const versionLabel = isInstalled
                        ? svc.version
                        : t('services.badges.notInstalled');
                      return (
                        <tr
                          key={svc.id}
                          data-testid={`dashboard-service-row-${svc.id}`}
                          data-selected={isSelected ? 'true' : 'false'}
                          onClick={(event) => {
                            if (
                              event.target instanceof HTMLElement &&
                              event.target.closest('button')
                            ) {
                              return;
                            }
                            handleSelectService(svc.id, event.currentTarget);
                          }}
                          className={[
                            'transition-colors duration-150 ease-[var(--ease-standard)]',
                            isSelected ? 'bg-brand-wash' : 'hover:bg-hover',
                          ].join(' ')}
                        >
                          <th scope="row" className="px-4 py-2.5 text-start font-normal">
                            <button
                              type="button"
                              aria-pressed={isSelected}
                              onClick={(event) =>
                                handleSelectService(svc.id, event.currentTarget)
                              }
                              className="flex w-full items-center gap-2.5 rounded-[var(--radius-chip)] text-start cursor-pointer"
                            >
                              <ServiceIcon
                                serviceId={svc.id}
                                name={svc.name}
                                category={asServiceCategory(svc.category)}
                                size={24}
                              />
                              <span className="truncate font-semibold text-primary">
                                {svc.name}
                              </span>
                              <Badge tone={svc.running ? 'running' : 'neutral'}>
                                {svc.running
                                  ? t('dashboard.statusRunning')
                                  : t('dashboard.statusStopped')}
                              </Badge>
                            </button>
                          </th>
                          <td className="px-3 py-2.5 whitespace-nowrap">
                            <MonoChip>{versionLabel}</MonoChip>
                          </td>
                          <td className="px-3 py-2.5 whitespace-nowrap">
                            {svc.ports.length > 0 ? (
                              <MonoChip>
                                {svc.ports.map((p) => `:${p}`).join(' / ')}
                              </MonoChip>
                            ) : (
                              <span className="text-xs text-muted">—</span>
                            )}
                          </td>
                          <td className="font-mono-ops px-3 py-2.5 whitespace-nowrap text-xs text-muted">
                            <bdi dir="ltr">
                              {formatBytesMb(svc.memoryBytes)} · {svc.cpuPercent.toFixed(1)}%
                            </bdi>
                          </td>
                          <td className="px-4 py-2.5 text-end whitespace-nowrap">
                            <div className="inline-flex items-center justify-end gap-1.5">
                              {svc.running ? (
                                <>
                                  <Button
                                    variant="outline"
                                    size="icon"
                                    aria-label={`${t('services.actions.restart')} ${svc.name}`}
                                    title={
                                      !isInstalled
                                        ? t('services.badges.notInstalled')
                                        : `${t('services.actions.restart')} ${svc.name}`
                                    }
                                    disabled={isBusy || !isInstalled}
                                    onClick={() => {
                                      void handleServiceAction(svc, 'restart');
                                    }}
                                  >
                                    <RotateCw
                                      className="h-3.5 w-3.5"
                                      strokeWidth={1.5}
                                      aria-hidden="true"
                                    />
                                  </Button>
                                  <Button
                                    variant="destructive"
                                    size="icon"
                                    aria-label={`${t('services.actions.stop')} ${svc.name}`}
                                    title={`${t('services.actions.stop')} ${svc.name}`}
                                    disabled={isBusy}
                                    onClick={() => {
                                      void handleServiceAction(svc, 'stop');
                                    }}
                                  >
                                    <Square
                                      className="h-3 w-3"
                                      strokeWidth={1.5}
                                      aria-hidden="true"
                                    />
                                  </Button>
                                </>
                              ) : (
                                <Button
                                  variant="primary"
                                  size="sm"
                                  aria-label={`${t('services.actions.start')} ${svc.name}`}
                                  title={
                                    !isInstalled
                                      ? t('services.badges.notInstalled')
                                      : undefined
                                  }
                                  disabled={isBusy || !isInstalled}
                                  onClick={() => {
                                    void handleServiceAction(svc, 'start');
                                  }}
                                >
                                  <Play
                                    className="h-3 w-3"
                                    strokeWidth={1.5}
                                    aria-hidden="true"
                                  />
                                  <span>{t('services.actions.start')}</span>
                                </Button>
                              )}
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </section>

            {/* Desktop Right Inspector Pane (>= 1080px) */}
            {!isNarrowLayout ? (
              <aside
                aria-label={t('dashboard.inspectorTitle')}
                className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] lg:col-span-4"
              >
                <div className="mb-3 border-b border-border-subtle pb-2.5">
                  <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                    {t('dashboard.inspectorTitle')}
                  </h2>
                </div>
                {renderInspectorContent(selectedService)}
              </aside>
            ) : null}
          </div>

          {/* Active Sites + Live Runtime Stream */}
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
            <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] lg:col-span-7">
              <div className="mb-3 flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                    {t('dashboard.activeSites')}
                  </h2>
                  <Badge tone="info">{topology.sites.length} .test</Badge>
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setActiveRoute('sites')}
                >
                  <span>{t('dashboard.viewAllSites')}</span>
                  <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                </Button>
              </div>

              <div className="divide-y divide-border-subtle">
                {topology.sites.slice(0, 5).map((site) => (
                  <div
                    key={site.id}
                    className="flex flex-wrap items-center justify-between gap-3 py-2.5"
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      <VendorTile vendor={frameworkToVendor(site.framework)} size={32} />
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <button
                            type="button"
                            onClick={() => openSiteDetail(site.id, site.domain)}
                            className="text-[13px] font-semibold text-brand-text hover:underline cursor-pointer"
                          >
                            <bdi dir="ltr">
                              {site.sslEnabled ? 'https://' : 'http://'}
                              {site.domain}
                            </bdi>
                          </button>
                          {site.phpVersion ? <MonoChip>PHP {site.phpVersion}</MonoChip> : null}
                          {site.nodeVersion ? <MonoChip>Node {site.nodeVersion}</MonoChip> : null}
                        </div>
                        <p className="font-mono-ops mt-0.5 truncate text-xs text-muted">
                          <bdi dir="ltr">{site.rootPath}</bdi>
                        </p>
                      </div>
                    </div>
                    <span className="font-mono-ops text-xs text-muted">
                      <bdi dir="ltr">
                        {formatBytesMb(site.memoryBytes)} · {site.cpuPercent.toFixed(1)}% CPU
                      </bdi>
                    </span>
                  </div>
                ))}
              </div>
            </section>

            <div className="flex flex-col gap-4 lg:col-span-5">
              <CodeWellDark
                title={t('dashboard.hybridLogTitle')}
                headerRight={<Badge tone="running">Channel 40ms</Badge>}
              >
                <div className="space-y-1">
                  <div>
                    <bdi dir="ltr">
                      [06:00:12] {topology.activeWebServer.toLowerCase()}:
                      {topology.activeWebServerVersion} listening on 127.0.0.1:80, :443
                    </bdi>
                  </div>
                  <div>
                    <bdi dir="ltr">
                      [06:00:12] php-cgi:{topology.globalPhpVersion} pool ready (:{topology.phpFastcgiPort} / xdebug :{topology.phpXdebugPort})
                    </bdi>
                  </div>
                  <div>
                    <bdi dir="ltr">
                      [06:00:13] mysql:8.4.3 (:3306) + mariadb:11.4.4 (:3307) healthy
                    </bdi>
                  </div>
                  <div>
                    <bdi dir="ltr">
                      [06:00:13] group:{topology.activeGroupName} ({topology.runningServicesCount}/
                      {topology.totalServicesCount} running)
                    </bdi>
                  </div>
                </div>
              </CodeWellDark>
            </div>
          </div>
        </>
      ) : null}

      {/* Narrow Viewport (< 1080px, Screen 46) Accessible Slide-Over Inspector Drawer */}
      {isNarrowLayout && drawerOpen && selectedService ? (
        <div
          data-testid="dashboard-inspector-drawer-scrim"
          className="myenv-overlay-scrim myenv-scrim flex justify-end"
          onClick={(event) => {
            if (event.target === event.currentTarget) {
              setDrawerOpen(false);
            }
          }}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby={drawerTitleId}
            data-testid="dashboard-inspector-drawer"
            className="flex h-full w-full max-w-[400px] flex-col border-s border-border-subtle bg-elevated text-primary shadow-[var(--shadow-overlay)] overscroll-contain"
          >
            <div className="flex items-center justify-between gap-2 border-b border-border-subtle px-4 py-3">
              <h2
                id={drawerTitleId}
                className="text-[15px] leading-[22px] font-semibold text-primary"
              >
                {t('dashboard.inspectorTitle')}
              </h2>
              <button
                ref={drawerCloseBtnRef}
                type="button"
                aria-label={t('dashboard.closeInspector')}
                onClick={() => setDrawerOpen(false)}
                className="inline-flex h-7 w-7 items-center justify-center rounded-[var(--radius-control)] text-muted hover:bg-hover hover:text-primary cursor-pointer"
              >
                <X className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
              </button>
            </div>
            <div className="flex-1 overflow-y-auto p-4">
              {renderInspectorContent(selectedService)}
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
