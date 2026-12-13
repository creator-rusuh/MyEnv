import { useCallback, useEffect, useId, useMemo, useState } from 'react';
import {
  ChevronDown,
  ChevronUp,
  FolderSync,
  Globe,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Settings2,
  ShieldAlert,
  ShieldCheck,
  Square,
  Terminal,
  Trash2,
  Wrench,
} from 'lucide-react';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
import { CustomModuleModal } from '@/features/services/CustomModuleModal';
import { PortConflictBanner } from '@/features/services/PortConflictBanner';
import { ServiceDetailPanel } from '@/features/services/ServiceDetailPanel';
import { ServiceIcon } from '@/features/services/ServiceIcon';
import { getHelperStatus } from '@/lib/phase1Ipc';
import {
  diagnoseServiceConflicts,
  listServicesCatalog,
  restartService,
  startService,
  stopService,
  type PortConflictDiagnosis,
  type ServiceCatalogItem,
  type ServiceRuntimeState,
} from '@/lib/phase2Ipc';
import {
  servicesControlCustomModule,
  servicesDeleteCustomModule,
  servicesEmbeddedFtpControl,
  servicesEmbeddedFtpStatus,
  servicesEmbeddedHttpControl,
  servicesEmbeddedHttpStatus,
  servicesListBundledTools,
  servicesListCustomModules,
  type BundledToolStatus,
  type CustomModuleAction,
  type CustomModuleRecord,
  type EmbeddedFtpStatus,
  type EmbeddedHttpStatus,
} from '@/lib/phase4Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

type ServiceFilterTab =
  | 'all'
  | 'core'
  | 'web_network'
  | 'language_runtime'
  | 'database'
  | 'cache_queue'
  | 'search_mail'
  | 'local_ai';

function matchesFilterTab(svc: ServiceCatalogItem, tab: ServiceFilterTab): boolean {
  if (tab === 'all') return true;
  if (tab === 'core') return svc.phase2Core;
  if (tab === 'web_network') {
    return svc.category === 'web_server' || svc.category === 'network';
  }
  if (tab === 'search_mail') {
    return svc.category === 'search_storage' || svc.category === 'mail';
  }
  return svc.category === tab;
}

const PRIMARY_WEB_SERVERS = ['nginx', 'apache', 'caddy'] as const;

export function resolveConflictTargetService(
  expectedOwnerId: string | null | undefined,
  catalog: readonly ServiceCatalogItem[],
): {
  serviceId: string;
  service: ServiceCatalogItem | undefined;
  version: string;
} {
  const normalizedOwner = expectedOwnerId?.trim() || null;
  const isWebServerGroup =
    normalizedOwner === null ||
    normalizedOwner === 'web_server' ||
    normalizedOwner === 'web_server_primary';

  let targetSvc: ServiceCatalogItem | undefined;

  if (!isWebServerGroup) {
    targetSvc = catalog.find(
      (item) =>
        item.id === normalizedOwner &&
        item.platformSupport.status !== 'unsupported_native',
    );
  }

  if (!targetSvc && (isWebServerGroup || normalizedOwner?.startsWith('web_server'))) {
    const supportedWebServers = PRIMARY_WEB_SERVERS.map((id) =>
      catalog.find(
        (item) =>
          item.id === id && item.platformSupport.status !== 'unsupported_native',
      ),
    ).filter((item): item is ServiceCatalogItem => item !== undefined);

    targetSvc =
      supportedWebServers.find((svc) => svc.runtimeState === 'running') ??
      supportedWebServers.find((svc) => Boolean(svc.activeVersion)) ??
      supportedWebServers.find((svc) => svc.installedVersions.length > 0) ??
      supportedWebServers[0];
  }

  const serviceId =
    targetSvc?.id ??
    (isWebServerGroup || normalizedOwner?.startsWith('web_server')
      ? 'nginx'
      : normalizedOwner ?? 'nginx');
  const version =
    targetSvc?.activeVersion ??
    targetSvc?.installedVersions[0]?.version ??
    (serviceId === 'nginx' ? '1.27.4' : 'default');

  return { serviceId, service: targetSvc, version };
}

function runtimeTone(state: ServiceRuntimeState): BadgeTone {
  if (state === 'running') return 'running';
  if (state === 'starting' || state === 'restarting' || state === 'degraded') {
    return 'warning';
  }
  if (state === 'error') return 'error';
  return 'neutral';
}

function customModuleTone(state: CustomModuleRecord['runtimeState']): BadgeTone {
  if (state === 'running') return 'running';
  if (state === 'error') return 'error';
  return 'neutral';
}

export function ServicesPage() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const bundledToolsPanelId = useId();
  const httpRootInputId = useId();
  const httpPortInputId = useId();
  const ftpRootInputId = useId();
  const ftpPortInputId = useId();

  const [catalog, setCatalog] = useState<ServiceCatalogItem[]>([]);
  const [conflicts, setConflicts] = useState<PortConflictDiagnosis[]>([]);
  const [conflictsDismissed, setConflictsDismissed] = useState(false);
  const [activeCategory, setActiveCategory] = useState<ServiceFilterTab>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedServiceId, setSelectedServiceId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyServiceId, setBusyServiceId] = useState<string | null>(null);

  // Phase 4 state: Custom User Modules (43), Embedded HTTP/FTP, Bundled Tools (9)
  const [customModules, setCustomModules] = useState<CustomModuleRecord[]>([]);
  const [customModalOpen, setCustomModalOpen] = useState(false);
  const [editingCustomModule, setEditingCustomModule] =
    useState<CustomModuleRecord | null>(null);
  const [busyCustomId, setBusyCustomId] = useState<string | null>(null);

  const [bundledTools, setBundledTools] = useState<BundledToolStatus[]>([]);
  const [bundledToolsExpanded, setBundledToolsExpanded] = useState(true);

  const [embeddedHttp, setEmbeddedHttp] = useState<EmbeddedHttpStatus | null>(null);
  const [httpRootDraft, setHttpRootDraft] = useState('C:\\Users\\dev\\Sites\\shop\\public');
  const [httpPortDraft, setHttpPortDraft] = useState('8080');
  const [httpDirListing, setHttpDirListing] = useState(true);
  const [httpBusy, setHttpBusy] = useState(false);

  const [embeddedFtp, setEmbeddedFtp] = useState<EmbeddedFtpStatus | null>(null);
  const [ftpRootDraft, setFtpRootDraft] = useState('C:\\Users\\dev\\Sites\\shop\\storage');
  const [ftpPortDraft, setFtpPortDraft] = useState('2121');
  const [ftpReadOnly, setFtpReadOnly] = useState(true);
  const [ftpBusy, setFtpBusy] = useState(false);

  const refreshAll = useCallback(async () => {
    setLoading(true);
    const [
      catalogRes,
      conflictsRes,
      customRes,
      bundledRes,
      httpRes,
      ftpRes,
    ] = await Promise.all([
      listServicesCatalog(),
      diagnoseServiceConflicts(),
      servicesListCustomModules(),
      servicesListBundledTools(),
      servicesEmbeddedHttpStatus(),
      servicesEmbeddedFtpStatus(),
    ]);
    if (catalogRes.ok) {
      setCatalog(catalogRes.data);
    }
    if (conflictsRes.ok) {
      setConflicts(conflictsRes.data);
      if (conflictsRes.data.length > 0) {
        setConflictsDismissed(false);
      }
    }
    if (customRes.ok) {
      setCustomModules(customRes.data);
    }
    if (bundledRes.ok) {
      setBundledTools(bundledRes.data);
    }
    if (httpRes.ok) {
      setEmbeddedHttp(httpRes.data);
      setHttpRootDraft(httpRes.data.rootDir);
      setHttpPortDraft(String(httpRes.data.port));
      setHttpDirListing(httpRes.data.directoryListing);
    }
    if (ftpRes.ok) {
      setEmbeddedFtp(ftpRes.data);
      setFtpRootDraft(ftpRes.data.rootDir);
      setFtpPortDraft(String(ftpRes.data.port));
      setFtpReadOnly(ftpRes.data.readOnly);
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const handleStart = useCallback(
    async (
      serviceId: string,
      version: string,
      portOverride?: number,
      options?: { suppressSuccessToast?: boolean },
    ): Promise<boolean> => {
      setBusyServiceId(serviceId);
      const res = await startService({ serviceId, version, portOverride });
      setBusyServiceId(null);
      if (res.ok) {
        if (!options?.suppressSuccessToast) {
          addToast({
            tone: 'success',
            title: `${serviceId} ${version}`,
            description: res.data.message,
          });
        }
        await refreshAll();
        return true;
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return false;
      }
    },
    [addToast, refreshAll],
  );

  const handleStop = useCallback(
    async (serviceId: string, version?: string) => {
      setBusyServiceId(serviceId);
      const res = await stopService({ serviceId, version });
      setBusyServiceId(null);
      if (res.ok) {
        addToast({
          tone: 'success',
          title: serviceId,
          description: res.data.message,
        });
        await refreshAll();
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    },
    [addToast, refreshAll],
  );

  const handleRestart = useCallback(
    async (serviceId: string, version: string) => {
      setBusyServiceId(serviceId);
      const res = await restartService({ serviceId, version });
      setBusyServiceId(null);
      if (res.ok) {
        addToast({
          tone: 'success',
          title: `${serviceId} ${version}`,
          description: res.data.message,
        });
        await refreshAll();
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    },
    [addToast, refreshAll],
  );

  const handleShiftConflictPorts = useCallback(
    async (conflict: PortConflictDiagnosis, targetPort: number) => {
      const {
        serviceId: targetServiceId,
        service: targetSvc,
        version,
      } = resolveConflictTargetService(conflict.expectedOwnerId, catalog);

      const started = await handleStart(targetServiceId, version, targetPort, {
        suppressSuccessToast: true,
      });
      if (started) {
        addToast({
          tone: 'success',
          title: t('portConflict.shiftedToastTitle'),
          description: t('portConflict.shiftedToastDesc', {
            service: targetSvc?.name ?? targetServiceId,
            ports:
              targetPort === 8080 || targetPort === 8443
                ? ':8080 / :8443'
                : `:${targetPort}`,
          }),
        });
      }
    },
    [catalog, handleStart, addToast, t],
  );

  const handleInspectHelper = useCallback(async () => {
    const helperRes = await getHelperStatus();
    if (helperRes.ok) {
      addToast({
        tone: 'success',
        title: t('portConflict.helperInspectedTitle'),
        description: `${helperRes.data.modeSummary} (${helperRes.data.pipeName})`,
      });
    } else {
      addToast({
        tone: 'error',
        title: helperRes.error.code,
        description: helperRes.error.message,
      });
    }
  }, [addToast, t]);

  const handleControlCustomModule = useCallback(
    async (mod: CustomModuleRecord, action: CustomModuleAction) => {
      setBusyCustomId(mod.id);
      const res = await servicesControlCustomModule(mod.id, action);
      setBusyCustomId(null);
      if (res.ok) {
        setCustomModules((prev) =>
          prev.map((item) => (item.id === mod.id ? res.data.module : item)),
        );
        addToast({
          tone: 'success',
          title: t('customModules.controlToastTitle'),
          description: res.data.message,
        });
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    },
    [addToast, t],
  );

  const handleDeleteCustomModule = useCallback(
    async (mod: CustomModuleRecord) => {
      setBusyCustomId(mod.id);
      const res = await servicesDeleteCustomModule(mod.id);
      setBusyCustomId(null);
      if (res.ok) {
        setCustomModules((prev) => prev.filter((item) => item.id !== mod.id));
        addToast({
          tone: 'success',
          title: t('customModules.deletedToastTitle'),
          description: t('customModules.deletedToastDesc', { label: mod.label }),
        });
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    },
    [addToast, t],
  );

  const handleEmbeddedHttpToggle = useCallback(async () => {
    const nextAction = embeddedHttp?.running ? 'stop' : 'start';
    const parsedPort = /^\d+$/.test(httpPortDraft.trim())
      ? Number.parseInt(httpPortDraft.trim(), 10)
      : undefined;
    setHttpBusy(true);
    const res = await servicesEmbeddedHttpControl(
      nextAction,
      httpRootDraft.trim() || undefined,
      parsedPort,
      httpDirListing,
    );
    setHttpBusy(false);
    if (res.ok) {
      setEmbeddedHttp(res.data);
      setHttpRootDraft(res.data.rootDir);
      setHttpPortDraft(String(res.data.port));
      setHttpDirListing(res.data.directoryListing);
      addToast({
        tone: 'success',
        title: t('embeddedServers.httpUpdatedToast'),
        description: res.data.running
          ? `${res.data.url} (${res.data.rootDir})`
          : t('embeddedServers.statusStopped'),
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  }, [embeddedHttp?.running, httpRootDraft, httpPortDraft, httpDirListing, addToast, t]);

  const handleEmbeddedFtpToggle = useCallback(async () => {
    const nextAction = embeddedFtp?.running ? 'stop' : 'start';
    const parsedPort = /^\d+$/.test(ftpPortDraft.trim())
      ? Number.parseInt(ftpPortDraft.trim(), 10)
      : undefined;
    setFtpBusy(true);
    const res = await servicesEmbeddedFtpControl(
      nextAction,
      ftpRootDraft.trim() || undefined,
      parsedPort,
      ftpReadOnly,
    );
    setFtpBusy(false);
    if (res.ok) {
      setEmbeddedFtp(res.data);
      setFtpRootDraft(res.data.rootDir);
      setFtpPortDraft(String(res.data.port));
      setFtpReadOnly(res.data.readOnly);
      addToast({
        tone: 'success',
        title: t('embeddedServers.ftpUpdatedToast'),
        description: res.data.running
          ? `${res.data.url} (${res.data.rootDir})`
          : t('embeddedServers.statusStopped'),
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  }, [embeddedFtp?.running, ftpRootDraft, ftpPortDraft, ftpReadOnly, addToast, t]);

  const coreCount = useMemo(
    () => catalog.filter((svc) => svc.phase2Core).length,
    [catalog],
  );
  const runningCount = useMemo(
    () => catalog.filter((svc) => svc.runtimeState === 'running').length,
    [catalog],
  );

  const categoryTabs: TabItem[] = useMemo(
    () => [
      {
        id: 'all',
        label: t('services.categories.all'),
        badge: <MonoChip>{catalog.length}</MonoChip>,
      },
      {
        id: 'core',
        label: t('services.categories.core'),
        badge: <MonoChip>{coreCount}</MonoChip>,
      },
      { id: 'web_network', label: t('services.categories.web_network') },
      { id: 'language_runtime', label: t('services.categories.language_runtime') },
      { id: 'database', label: t('services.categories.database') },
      { id: 'cache_queue', label: t('services.categories.cache_queue') },
      { id: 'search_mail', label: t('services.categories.search_mail') },
      { id: 'local_ai', label: t('services.categories.local_ai') },
    ],
    [catalog.length, coreCount, t],
  );

  const filteredServices = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    return catalog
      .filter((svc) => matchesFilterTab(svc, activeCategory))
      .filter((svc) => {
        if (!query) return true;
        const portsText = Object.values(svc.defaultPorts)
          .map((p) => `:${p}`)
          .join(' ');
        return (
          svc.name.toLowerCase().includes(query) ||
          svc.id.toLowerCase().includes(query) ||
          svc.windowsNotes.toLowerCase().includes(query) ||
          portsText.includes(query)
        );
      })
      .sort((a, b) => {
        if (a.phase2Core !== b.phase2Core) {
          return a.phase2Core ? -1 : 1;
        }
        return 0;
      });
  }, [catalog, activeCategory, searchQuery]);

  const selectedService = useMemo(
    () => catalog.find((svc) => svc.id === selectedServiceId) ?? null,
    [catalog, selectedServiceId],
  );

  return (
    <div
      className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4"
      data-testid="services-page"
    >
      {/* Port-Conflict Diagnosis Banner (04) */}
      {!conflictsDismissed && conflicts.length > 0 ? (
        <PortConflictBanner
          conflicts={conflicts}
          onShiftPorts={(conflict, targetPort) => {
            void handleShiftConflictPorts(conflict, targetPort);
          }}
          onInspectHelper={() => {
            void handleInspectHelper();
          }}
          onRefresh={() => {
            void refreshAll();
          }}
          onDismiss={() => setConflictsDismissed(true)}
          isBusy={busyServiceId !== null}
        />
      ) : null}

      {selectedService ? (
        <ServiceDetailPanel
          service={selectedService}
          onBack={() => setSelectedServiceId(null)}
          onStart={async (serviceId, version) => {
            await handleStart(serviceId, version);
          }}
          onStop={handleStop}
          onRestart={handleRestart}
          busyAction={busyServiceId === selectedService.id}
        />
      ) : (
        <>
          {/* Summary & Filter Controls */}
          <section className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                    {t('services.title')}
                  </h2>
                  <Badge tone="neutral" dot={false} data-testid="services-total-badge">
                    {t('services.summaryTotal', { count: catalog.length })}
                  </Badge>
                  <Badge tone="info" dot={false} data-testid="services-core-badge">
                    {t('services.summaryCore', { count: coreCount })}
                  </Badge>
                  <Badge tone="running" data-testid="services-running-badge">
                    {t('services.summaryRunning', { count: runningCount })}
                  </Badge>
                </div>
                <p className="text-xs leading-4 text-muted">
                  {t('services.subtitle')}
                </p>
              </div>

              <div className="flex flex-wrap shrink-0 items-center gap-2">
                <Button
                  variant="primary"
                  size="sm"
                  data-testid="add-custom-module-btn"
                  onClick={() => {
                    setEditingCustomModule(null);
                    setCustomModalOpen(true);
                  }}
                >
                  <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('customModules.addCta')}</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    setConflictsDismissed(false);
                    void refreshAll();
                  }}
                >
                  <ShieldAlert
                    className="h-3.5 w-3.5"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                  <span>{t('services.diagnosePorts')}</span>
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    void refreshAll();
                  }}
                >
                  <RefreshCw
                    className="h-3.5 w-3.5"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                  <span>{t('services.refresh')}</span>
                </Button>
              </div>
            </div>

            <div role="search" className="flex flex-col gap-3">
              <div className="relative max-w-[460px]">
                <Search
                  className="pointer-events-none absolute start-2.5 top-2.5 h-4 w-4 text-muted"
                  strokeWidth={1.5}
                  aria-hidden="true"
                />
                <Input
                  type="search"
                  value={searchQuery}
                  onChange={(event) => setSearchQuery(event.target.value)}
                  aria-label={t('services.searchLabel')}
                  placeholder={t('services.searchPlaceholder')}
                  autoComplete="off"
                  spellCheck={false}
                  className="ps-8"
                  data-testid="services-search-input"
                />
              </div>

              <Tabs
                items={categoryTabs}
                value={activeCategory}
                onValueChange={(id) => setActiveCategory(id as ServiceFilterTab)}
                ariaLabel={t('services.categoryTabsLabel')}
                idPrefix="services-cat"
              />
            </div>
          </section>

          {/* Services Catalog Grid (Exact 33 Built-in Modules) */}
          {loading ? (
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-8 text-center text-xs text-muted">
              {t('services.loading')}
            </div>
          ) : filteredServices.length === 0 ? (
            <section
              data-testid="services-empty-filtered"
              className="flex flex-col items-center justify-center gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-8 text-center"
            >
              <p className="text-sm font-semibold text-primary">
                {t('services.emptyFilteredTitle')}
              </p>
              <p className="max-w-[52ch] text-xs text-muted">
                {t('services.emptyFilteredDesc', {
                  query: searchQuery || activeCategory,
                })}
              </p>
              <Button
                variant="outline"
                size="sm"
                onClick={() => {
                  setSearchQuery('');
                  setActiveCategory('all');
                }}
              >
                {t('services.actions.resetFilters')}
              </Button>
            </section>
          ) : (
            <div
              className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3"
              data-testid="services-catalog-grid"
            >
              {filteredServices.map((svc) => {
                const isUnsupported =
                  svc.platformSupport.status === 'unsupported_native';
                const isCommunity =
                  svc.platformSupport.status === 'community_windows_build';
                const isRunning = svc.runtimeState === 'running';
                const isBusy = busyServiceId === svc.id;
                const version =
                  svc.activeVersion ?? svc.installedVersions[0]?.version ?? null;
                const ports = Object.entries(svc.defaultPorts);

                return (
                  <article
                    key={svc.id}
                    data-testid={`service-card-${svc.id}`}
                    data-phase2-core={svc.phase2Core ? 'true' : 'false'}
                    data-unsupported={isUnsupported ? 'true' : 'false'}
                    aria-disabled={isUnsupported ? 'true' : undefined}
                    className={[
                      'flex flex-col justify-between gap-3 rounded-[var(--radius-card)] border p-4',
                      isUnsupported
                        ? 'border-border-subtle bg-disabled text-disabled-text'
                        : svc.phase2Core
                          ? 'border-brand-border bg-surface shadow-[var(--shadow-card)]'
                          : 'border-border-subtle bg-surface shadow-[var(--shadow-card)]',
                    ].join(' ')}
                  >
                    <div className="space-y-2.5">
                      <div className="flex items-start justify-between gap-2">
                        <div className="flex min-w-0 items-center gap-2.5">
                          <ServiceIcon
                            serviceId={svc.id}
                            name={svc.name}
                            category={svc.category}
                            size={32}
                            disabled={isUnsupported}
                          />
                          <div className="min-w-0">
                            <h3 className="truncate text-[14px] leading-5 font-semibold text-primary">
                              {svc.name}
                            </h3>
                            <div className="mt-0.5 flex flex-wrap items-center gap-1.5">
                              {version ? (
                                <MonoChip emphasis="primary">v{version}</MonoChip>
                              ) : (
                                <MonoChip>{t('services.badges.notInstalled')}</MonoChip>
                              )}
                              {svc.runningPid ? (
                                <MonoChip>PID {svc.runningPid}</MonoChip>
                              ) : null}
                            </div>
                          </div>
                        </div>

                        <Badge tone={runtimeTone(svc.runtimeState)}>
                          {t(`services.status.${svc.runtimeState}`)}
                        </Badge>
                      </div>

                      {/* Badges & Ports */}
                      <div className="flex flex-wrap items-center gap-1.5">
                        {svc.phase2Core ? (
                          <Badge tone="info" dot={false}>
                            {t('services.badges.phase2Core')}
                          </Badge>
                        ) : null}

                        {isCommunity ? (
                          <Badge tone="warning" dot={false}>
                            {t('services.badges.communityWindowsBuild')}
                          </Badge>
                        ) : null}

                        {isUnsupported ? (
                          <Badge tone="neutral" dot={false}>
                            {t('services.badges.linuxMacWslOnly')}
                          </Badge>
                        ) : null}

                        {svc.id === 'mariadb' ? (
                          <Badge tone="info" dot={false}>
                            {t('services.badges.parallelMariaDb')}
                          </Badge>
                        ) : null}

                        {svc.dataDirProtected ? (
                          <Badge tone="neutral" dot={false}>
                            <ShieldCheck
                              className="me-1 inline h-3 w-3"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            {t('services.badges.dataDirProtected')}
                          </Badge>
                        ) : null}

                        {ports.map(([portKey, portVal]) => (
                          <MonoChip key={portKey}>:{portVal}</MonoChip>
                        ))}
                      </div>

                      <p
                        className={[
                          'text-xs leading-4',
                          isUnsupported ? 'text-disabled-text' : 'text-muted',
                        ].join(' ')}
                      >
                        {svc.platformSupport.status === 'unsupported_native'
                          ? svc.platformSupport.reason
                          : svc.windowsNotes}
                      </p>
                    </div>

                    {/* Actions Row */}
                    <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-3">
                      {isUnsupported ? (
                        <Button
                          variant="outline"
                          size="sm"
                          disabled
                          className="w-full"
                          data-testid={`service-unsupported-btn-${svc.id}`}
                        >
                          {t('services.actions.unsupportedAction')}
                        </Button>
                      ) : (
                        <>
                          <div className="flex items-center gap-1.5">
                            {isRunning ? (
                              <>
                                <Button
                                  variant="destructive"
                                  size="sm"
                                  disabled={isBusy}
                                  onClick={() => {
                                    void handleStop(svc.id, version ?? undefined);
                                  }}
                                >
                                  <Square
                                    className="h-3 w-3"
                                    strokeWidth={1.5}
                                    aria-hidden="true"
                                  />
                                  <span>{t('services.actions.stop')}</span>
                                </Button>
                                <Button
                                  variant="outline"
                                  size="icon"
                                  disabled={isBusy || !version}
                                  aria-label={`${t('services.actions.restart')} ${svc.name}`}
                                  title={t('services.actions.restart')}
                                  onClick={() => {
                                    if (version) {
                                      void handleRestart(svc.id, version);
                                    }
                                  }}
                                >
                                  <RotateCcw
                                    className="h-3.5 w-3.5"
                                    strokeWidth={1.5}
                                    aria-hidden="true"
                                  />
                                </Button>
                              </>
                            ) : (
                              <Button
                                variant="primary"
                                size="sm"
                                disabled={isBusy || !version}
                                onClick={() => {
                                  if (version) {
                                    void handleStart(svc.id, version);
                                  }
                                }}
                              >
                                <Play
                                  className="h-3.5 w-3.5"
                                  strokeWidth={1.5}
                                  aria-hidden="true"
                                />
                                <span>{t('services.actions.start')}</span>
                              </Button>
                            )}
                          </div>

                          <Button
                            variant="outline"
                            size="sm"
                            onClick={() => setSelectedServiceId(svc.id)}
                            data-testid={`service-configure-btn-${svc.id}`}
                          >
                            <Settings2
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            <span>{t('services.actions.configure')}</span>
                          </Button>
                        </>
                      )}
                    </div>
                  </article>
                );
              })}
            </div>
          )}

          {/* Embedded Instant Servers Quick-Control Bar (httpserver :8080 & ftp-srv :2121) */}
          <section
            data-testid="embedded-servers-section"
            className="space-y-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
          >
            <div className="space-y-1">
              <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('embeddedServers.sectionTitle')}
              </h3>
              <p className="text-xs leading-4 text-muted">
                {t('embeddedServers.sectionSubtitle')}
              </p>
            </div>

            <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
              {/* Instant Static HTTP Server (:8080) */}
              <div
                data-testid="embedded-http-card"
                className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
              >
                <div className="space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-control)] border border-border-subtle bg-subtle text-brand-text">
                        <Globe className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
                      </span>
                      <div>
                        <p className="text-[13px] font-semibold text-primary">
                          {t('embeddedServers.httpTitle')}
                        </p>
                        <div className="mt-0.5 flex flex-wrap items-center gap-1.5">
                          <MonoChip emphasis="primary">
                            {embeddedHttp?.url ?? `http://127.0.0.1:${httpPortDraft}`}
                          </MonoChip>
                          {embeddedHttp && embeddedHttp.requestCount > 0 ? (
                            <MonoChip>
                              {t('embeddedServers.requestsBadge', {
                                count: embeddedHttp.requestCount,
                              })}
                            </MonoChip>
                          ) : null}
                        </div>
                      </div>
                    </div>

                    <Badge tone={embeddedHttp?.running ? 'running' : 'neutral'}>
                      {embeddedHttp?.running
                        ? t('embeddedServers.statusRunning')
                        : t('embeddedServers.statusStopped')}
                    </Badge>
                  </div>

                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_104px]">
                    <div className="flex flex-col">
                      <label
                        htmlFor={httpRootInputId}
                        className="mb-1 text-xs font-medium text-muted"
                      >
                        {t('embeddedServers.rootDirLabel')}
                      </label>
                      <input
                        id={httpRootInputId}
                        type="text"
                        dir="ltr"
                        value={httpRootDraft}
                        spellCheck={false}
                        data-testid="embedded-http-root-input"
                        onChange={(event) => setHttpRootDraft(event.target.value)}
                        className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                      />
                    </div>
                    <div className="flex flex-col">
                      <label
                        htmlFor={httpPortInputId}
                        className="mb-1 text-xs font-medium text-muted"
                      >
                        {t('embeddedServers.portLabel')}
                      </label>
                      <input
                        id={httpPortInputId}
                        type="text"
                        inputMode="numeric"
                        dir="ltr"
                        value={httpPortDraft}
                        data-testid="embedded-http-port-input"
                        onChange={(event) => setHttpPortDraft(event.target.value)}
                        className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                      />
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-2.5">
                  <div className="flex items-center gap-2">
                    <Switch
                      accent="brand"
                      checked={httpDirListing}
                      onCheckedChange={setHttpDirListing}
                      label={t('embeddedServers.directoryListingLabel')}
                      data-testid="embedded-http-listing-switch"
                    />
                    <span className="text-xs text-muted">
                      {t('embeddedServers.directoryListingLabel')}
                    </span>
                  </div>

                  <Button
                    variant={embeddedHttp?.running ? 'destructive' : 'primary'}
                    size="sm"
                    disabled={httpBusy}
                    data-testid="embedded-http-toggle-btn"
                    onClick={() => {
                      void handleEmbeddedHttpToggle();
                    }}
                  >
                    {embeddedHttp?.running ? (
                      <>
                        <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('embeddedServers.stop')}</span>
                      </>
                    ) : (
                      <>
                        <Play className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('embeddedServers.start')}</span>
                      </>
                    )}
                  </Button>
                </div>
              </div>

              {/* Embedded FTP Server (:2121) */}
              <div
                data-testid="embedded-ftp-card"
                className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
              >
                <div className="space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <span className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-control)] border border-border-subtle bg-subtle text-brand-text">
                        <FolderSync
                          className="h-4 w-4"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                      </span>
                      <div>
                        <p className="text-[13px] font-semibold text-primary">
                          {t('embeddedServers.ftpTitle')}
                        </p>
                        <div className="mt-0.5 flex flex-wrap items-center gap-1.5">
                          <MonoChip emphasis="primary">
                            {embeddedFtp?.url ?? `ftp://127.0.0.1:${ftpPortDraft}`}
                          </MonoChip>
                          {embeddedFtp ? (
                            <MonoChip>
                              {t('embeddedServers.connectionsBadge', {
                                count: embeddedFtp.activeConnections,
                              })}
                            </MonoChip>
                          ) : null}
                        </div>
                      </div>
                    </div>

                    <Badge tone={embeddedFtp?.running ? 'running' : 'neutral'}>
                      {embeddedFtp?.running
                        ? t('embeddedServers.statusRunning')
                        : t('embeddedServers.statusStopped')}
                    </Badge>
                  </div>

                  <div className="grid grid-cols-1 gap-2 sm:grid-cols-[1fr_104px]">
                    <div className="flex flex-col">
                      <label
                        htmlFor={ftpRootInputId}
                        className="mb-1 text-xs font-medium text-muted"
                      >
                        {t('embeddedServers.rootDirLabel')}
                      </label>
                      <input
                        id={ftpRootInputId}
                        type="text"
                        dir="ltr"
                        value={ftpRootDraft}
                        spellCheck={false}
                        data-testid="embedded-ftp-root-input"
                        onChange={(event) => setFtpRootDraft(event.target.value)}
                        className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                      />
                    </div>
                    <div className="flex flex-col">
                      <label
                        htmlFor={ftpPortInputId}
                        className="mb-1 text-xs font-medium text-muted"
                      >
                        {t('embeddedServers.portLabel')}
                      </label>
                      <input
                        id={ftpPortInputId}
                        type="text"
                        inputMode="numeric"
                        dir="ltr"
                        value={ftpPortDraft}
                        data-testid="embedded-ftp-port-input"
                        onChange={(event) => setFtpPortDraft(event.target.value)}
                        className="font-mono-ops h-8 rounded-[var(--radius-control)] border border-border-strong bg-surface px-2.5 text-xs text-primary focus:border-brand-accent"
                      />
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-2.5">
                  <div className="flex items-center gap-2">
                    <Switch
                      accent="brand"
                      checked={ftpReadOnly}
                      onCheckedChange={setFtpReadOnly}
                      label={t('embeddedServers.readOnlyLabel')}
                      data-testid="embedded-ftp-readonly-switch"
                    />
                    <span className="text-xs text-muted">
                      {t('embeddedServers.readOnlyLabel')}
                    </span>
                  </div>

                  <Button
                    variant={embeddedFtp?.running ? 'destructive' : 'primary'}
                    size="sm"
                    disabled={ftpBusy}
                    data-testid="embedded-ftp-toggle-btn"
                    onClick={() => {
                      void handleEmbeddedFtpToggle();
                    }}
                  >
                    {embeddedFtp?.running ? (
                      <>
                        <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('embeddedServers.stop')}</span>
                      </>
                    ) : (
                      <>
                        <Play className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                        <span>{t('embeddedServers.start')}</span>
                      </>
                    )}
                  </Button>
                </div>
              </div>
            </div>
          </section>

          {/* Custom User Modules Panel (Screen 43 — Non-Shell CreateProcessW) */}
          <section
            data-testid="custom-modules-section"
            className="space-y-4 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
          >
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <Terminal
                    className="h-4 w-4 text-brand-accent"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                  <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                    {t('customModules.sectionTitle')}
                  </h3>
                  <Badge tone="neutral" dot={false}>
                    {t('customModules.countBadge', { count: customModules.length })}
                  </Badge>
                  <Badge tone="info" dot={false}>
                    {t('customModules.nonShellBadge')}
                  </Badge>
                </div>
                <p className="text-xs leading-4 text-muted">
                  {t('customModules.sectionSubtitle')}
                </p>
              </div>

              <Button
                variant="outline"
                size="sm"
                data-testid="custom-modules-section-add-btn"
                onClick={() => {
                  setEditingCustomModule(null);
                  setCustomModalOpen(true);
                }}
              >
                <Plus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                <span>{t('customModules.addCta')}</span>
              </Button>
            </div>

            {customModules.length === 0 ? (
              <div
                data-testid="custom-modules-empty"
                className="flex flex-col items-center justify-center gap-2 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-6 text-center"
              >
                <p className="text-[13px] font-semibold text-primary">
                  {t('customModules.emptyTitle')}
                </p>
                <p className="max-w-[56ch] text-xs leading-4 text-muted">
                  {t('customModules.emptyDesc')}
                </p>
              </div>
            ) : (
              <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
                {customModules.map((mod) => {
                  const isRunning = mod.runtimeState === 'running';
                  const isBusy = busyCustomId === mod.id;
                  return (
                    <div
                      key={mod.id}
                      data-testid={`custom-module-card-${mod.id}`}
                      className="flex flex-col justify-between gap-3 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
                    >
                      <div className="space-y-2">
                        <div className="flex items-start justify-between gap-2">
                          <div className="min-w-0">
                            <p className="truncate text-[14px] leading-5 font-semibold text-primary">
                              {mod.label}
                            </p>
                            <p className="font-mono-ops mt-0.5 truncate text-xs text-muted">
                              <bdi dir="ltr">{mod.executable}</bdi>
                            </p>
                          </div>

                          <Badge tone={customModuleTone(mod.runtimeState)}>
                            {t(`services.status.${mod.runtimeState}`)}
                          </Badge>
                        </div>

                        <div className="flex flex-wrap items-center gap-1.5">
                          <Badge tone="neutral" dot={false}>
                            {mod.runMode === 'daemon'
                              ? t('customModules.modeDaemon')
                              : t('customModules.modeOneshot')}
                          </Badge>
                          {mod.declaredPort ? (
                            <MonoChip emphasis="primary">:{mod.declaredPort}</MonoChip>
                          ) : null}
                          {mod.runningPid ? <MonoChip>PID {mod.runningPid}</MonoChip> : null}
                          {mod.isTray ? (
                            <Badge tone="info" dot={false}>
                              {t('customModules.trayBadge')}
                            </Badge>
                          ) : null}
                          {mod.sha256Expected ? (
                            <Badge tone="running" dot={false}>
                              <ShieldCheck
                                className="me-1 inline h-3 w-3"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                              {t('customModules.sha256Badge')}
                            </Badge>
                          ) : null}
                        </div>

                        <div className="space-y-1">
                          <p className="text-xs font-medium text-muted">
                            {t('customModules.argvPreviewLabel')}
                          </p>
                          <div className="flex flex-wrap items-center gap-1">
                            {mod.args.length === 0 ? (
                              <span className="text-xs text-muted">
                                {t('customModules.noArgs')}
                              </span>
                            ) : (
                              mod.args.map((arg, idx) => (
                                <MonoChip key={`${mod.id}-arg-${idx}`}>{arg}</MonoChip>
                              ))
                            )}
                          </div>
                        </div>

                        {mod.workingDir ? (
                          <p className="text-xs text-muted">
                            <span>{t('customModules.workingDirLabel')}: </span>
                            <bdi dir="ltr" className="font-mono-ops text-primary">
                              {mod.workingDir}
                            </bdi>
                          </p>
                        ) : null}
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-2.5">
                        <div className="flex items-center gap-1.5">
                          {isRunning ? (
                            <>
                              <Button
                                variant="destructive"
                                size="sm"
                                disabled={isBusy}
                                data-testid={`custom-module-stop-${mod.id}`}
                                onClick={() => {
                                  void handleControlCustomModule(mod, 'stop');
                                }}
                              >
                                <Square
                                  className="h-3 w-3"
                                  strokeWidth={1.5}
                                  aria-hidden="true"
                                />
                                <span>{t('customModules.stop')}</span>
                              </Button>
                              <Button
                                variant="outline"
                                size="icon"
                                disabled={isBusy}
                                aria-label={`${t('customModules.restart')} ${mod.label}`}
                                onClick={() => {
                                  void handleControlCustomModule(mod, 'restart');
                                }}
                              >
                                <RotateCcw
                                  className="h-3.5 w-3.5"
                                  strokeWidth={1.5}
                                  aria-hidden="true"
                                />
                              </Button>
                            </>
                          ) : (
                            <Button
                              variant="primary"
                              size="sm"
                              disabled={isBusy}
                              data-testid={`custom-module-start-${mod.id}`}
                              onClick={() => {
                                void handleControlCustomModule(mod, 'start');
                              }}
                            >
                              <Play
                                className="h-3.5 w-3.5"
                                strokeWidth={1.5}
                                aria-hidden="true"
                              />
                              <span>
                                {mod.runMode === 'oneshot'
                                  ? t('customModules.runOnce')
                                  : t('customModules.start')}
                              </span>
                            </Button>
                          )}
                        </div>

                        <div className="flex items-center gap-1.5">
                          <Button
                            variant="outline"
                            size="sm"
                            disabled={isBusy}
                            data-testid={`custom-module-edit-${mod.id}`}
                            onClick={() => {
                              setEditingCustomModule(mod);
                              setCustomModalOpen(true);
                            }}
                          >
                            <Pencil
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            <span>{t('customModules.edit')}</span>
                          </Button>
                          <Button
                            variant="destructive"
                            size="sm"
                            disabled={isBusy}
                            data-testid={`custom-module-delete-${mod.id}`}
                            onClick={() => {
                              void handleDeleteCustomModule(mod);
                            }}
                          >
                            <Trash2
                              className="h-3.5 w-3.5"
                              strokeWidth={1.5}
                              aria-hidden="true"
                            />
                            <span>{t('customModules.delete')}</span>
                          </Button>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>

          {/* Bundled Developer Tools Strip (9 Tools) */}
          <section
            data-testid="bundled-tools-section"
            className="space-y-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
          >
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <Wrench
                    className="h-4 w-4 text-brand-accent"
                    strokeWidth={1.5}
                    aria-hidden="true"
                  />
                  <h3 className="text-[15px] leading-[22px] font-semibold text-primary">
                    {t('bundledTools.sectionTitle')}
                  </h3>
                  <Badge tone="neutral" dot={false} data-testid="bundled-tools-count-badge">
                    {t('bundledTools.countBadge', { count: bundledTools.length })}
                  </Badge>
                </div>
                <p className="text-xs leading-4 text-muted">
                  {t('bundledTools.sectionSubtitle')}
                </p>
              </div>

              <Button
                variant="outline"
                size="sm"
                aria-expanded={bundledToolsExpanded}
                aria-controls={bundledToolsPanelId}
                data-testid="bundled-tools-toggle-btn"
                onClick={() => setBundledToolsExpanded((prev) => !prev)}
              >
                {bundledToolsExpanded ? (
                  <>
                    <ChevronUp className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                    <span>{t('bundledTools.toggleCollapse')}</span>
                  </>
                ) : (
                  <>
                    <ChevronDown
                      className="h-3.5 w-3.5"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                    <span>{t('bundledTools.toggleExpand')}</span>
                  </>
                )}
              </Button>
            </div>

            {bundledToolsExpanded ? (
              <div
                id={bundledToolsPanelId}
                className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3"
                data-testid="bundled-tools-grid"
              >
                {bundledTools.map((tool) => (
                  <div
                    key={tool.id}
                    data-testid={`bundled-tool-card-${tool.id}`}
                    className="flex flex-col justify-between gap-2.5 rounded-[var(--radius-control)] border border-border-subtle bg-canvas p-3"
                  >
                    <div className="space-y-1.5">
                      <div className="flex items-start justify-between gap-2">
                        <p className="text-[13px] leading-5 font-semibold text-primary">
                          {tool.name}
                        </p>
                        <Badge tone={tool.installed ? 'running' : 'neutral'}>
                          {tool.installed
                            ? t('bundledTools.statusInstalled')
                            : t('bundledTools.statusOnDemand')}
                        </Badge>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge tone="info" dot={false}>
                          {t(`bundledTools.categories.${tool.category}`)}
                        </Badge>
                        <MonoChip>{tool.archiveType}</MonoChip>
                        {tool.dependencies.map((dep) => (
                          <MonoChip key={`${tool.id}-dep-${dep}`}>
                            {t('bundledTools.depsLabel')}: {dep}
                          </MonoChip>
                        ))}
                      </div>

                      <p className="text-xs leading-4 text-muted">{tool.windowsNotes}</p>
                    </div>

                    <p className="font-mono-ops truncate border-t border-border-subtle pt-2 text-xs text-muted">
                      <bdi dir="ltr">{tool.resolvedPath}</bdi>
                    </p>
                  </div>
                ))}
              </div>
            ) : null}
          </section>
        </>
      )}

      <CustomModuleModal
        open={customModalOpen}
        editingModule={editingCustomModule}
        onClose={() => {
          setCustomModalOpen(false);
          setEditingCustomModule(null);
        }}
        onSaved={(record) => {
          setCustomModules((prev) => {
            const exists = prev.some((item) => item.id === record.id);
            if (exists) {
              return prev.map((item) => (item.id === record.id ? record : item));
            }
            return [record, ...prev];
          });
        }}
      />
    </div>
  );
}
