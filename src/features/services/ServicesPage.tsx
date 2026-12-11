import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Settings2,
  ShieldAlert,
  ShieldCheck,
  Square,
} from 'lucide-react';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { MonoChip } from '@/components/ui/MonoChip';
import { Tabs, type TabItem } from '@/components/ui/Tabs';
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

export function ServicesPage() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);

  const [catalog, setCatalog] = useState<ServiceCatalogItem[]>([]);
  const [conflicts, setConflicts] = useState<PortConflictDiagnosis[]>([]);
  const [conflictsDismissed, setConflictsDismissed] = useState(false);
  const [activeCategory, setActiveCategory] = useState<ServiceFilterTab>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedServiceId, setSelectedServiceId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [busyServiceId, setBusyServiceId] = useState<string | null>(null);

  const refreshAll = useCallback(async () => {
    setLoading(true);
    const [catalogRes, conflictsRes] = await Promise.all([
      listServicesCatalog(),
      diagnoseServiceConflicts(),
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
        // Highlight Phase 2 core modules first, keep deterministic manifest order within groups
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
          <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)] space-y-4">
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

              <div className="flex shrink-0 items-center gap-2">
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

          {/* Services Catalog Grid */}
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
                              className="inline h-3 w-3 me-1"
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
        </>
      )}
    </div>
  );
}
