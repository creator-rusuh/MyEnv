import { useState } from 'react';
import {
  ArrowLeft,
  ChevronRight,
  MoreHorizontal,
  RefreshCw,
  RotateCcw,
  Square,
  Terminal,
  Wrench,
} from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import {
  dashboardGetTopology,
  dashboardReapplyAll,
  dashboardReloadAll,
  startupGroupsStart,
  startupGroupsStop,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import {
  isLatestStackOperationSeq,
  nextStackOperationSeq,
  useAppStore,
  type AppRoute,
} from '@/stores/useAppStore';

export type PageHeaderSidebarMode = 'expanded' | 'collapsed' | 'narrow';

export interface BreadcrumbEntry {
  label: string;
  onClick?: () => void;
}

export interface PageHeaderProps {
  sidebar?: PageHeaderSidebarMode;
  title?: string;
  breadcrumbs?: BreadcrumbEntry[];
  className?: string;
}

const ROUTE_TITLE_KEYS: Record<AppRoute, string> = {
  dashboard: 'nav.dashboard',
  'startup-groups': 'nav.startupGroups',
  sites: 'nav.sites',
  services: 'nav.services',
  databases: 'nav.databases',
  network: 'nav.network',
  environment: 'nav.environment',
  debug: 'nav.debug',
  cron: 'nav.cron',
  'ai-mcp': 'nav.aiMcp',
  settings: 'nav.settings',
};

export function PageHeader({
  sidebar,
  title,
  breadcrumbs,
  className = '',
}: PageHeaderProps) {
  const { t } = useI18n();
  const activeRoute = useAppStore((s) => s.activeRoute);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const sidebarCollapsed = useAppStore((s) => s.sidebarCollapsed);
  const activeGroup = useAppStore((s) => s.activeGroup);
  const masterPowerOn = useAppStore((s) => s.masterPowerOn);
  const setMasterPowerOn = useAppStore((s) => s.setMasterPowerOn);
  const stopAllServices = useAppStore((s) => s.stopAllServices);
  const activeDrawer = useAppStore((s) => s.activeDrawer);
  const toggleDrawer = useAppStore((s) => s.toggleDrawer);
  const addToast = useAppStore((s) => s.addToast);
  const syncFromTopology = useAppStore((s) => s.syncFromTopology);
  const bumpStackRevision = useAppStore((s) => s.bumpStackRevision);
  const selectedSiteDomain = useAppStore((s) => s.selectedSiteDomain);
  const closeSiteDetail = useAppStore((s) => s.closeSiteDetail);

  const [overflowOpen, setOverflowOpen] = useState(false);
  const [busyAction, setBusyAction] = useState<'power' | 'reapply' | 'reload' | null>(null);

  const effectiveMode: PageHeaderSidebarMode =
    sidebar ?? (sidebarCollapsed ? 'collapsed' : 'expanded');
  const isNarrow = effectiveMode === 'narrow';
  const resolvedTitle = title ?? t(ROUTE_TITLE_KEYS[activeRoute]);
  const resolvedBreadcrumbs: BreadcrumbEntry[] | undefined =
    breadcrumbs ??
    (activeRoute === 'sites' && selectedSiteDomain
      ? [
          {
            label: t('nav.sites'),
            onClick: () => closeSiteDetail(),
          },
          { label: selectedSiteDomain },
        ]
      : undefined);

  const handleMasterPowerToggle = (next: boolean) => {
    const seq = nextStackOperationSeq();
    const targetGroupId = activeGroup.id;
    const targetGroupName = activeGroup.name;

    // Immediate optimistic update for crisp desktop feedback
    setMasterPowerOn(next);
    setBusyAction('power');

    if (next) {
      addToast({
        tone: 'success',
        title: t('toast.stackStartedTitle'),
        description: t('toast.stackStartedDesc', { group: targetGroupName }),
      });
    } else {
      addToast({
        tone: 'undo',
        title: t('toast.stackStoppedTitle'),
        description: t('toast.stackStoppedDesc', { group: targetGroupName }),
        durationMs: 8000,
        onUndo: () => {
          const undoSeq = nextStackOperationSeq();
          setMasterPowerOn(true);
          void startupGroupsStart(targetGroupId).then(async (undoRes) => {
            if (!isLatestStackOperationSeq(undoSeq)) return;
            if (undoRes.ok) {
              const topoRes = await dashboardGetTopology();
              if (isLatestStackOperationSeq(undoSeq) && topoRes.ok) {
                syncFromTopology(topoRes.data);
                bumpStackRevision();
              }
            }
          });
        },
      });
    }

    const opPromise = next
      ? startupGroupsStart(targetGroupId)
      : startupGroupsStop(targetGroupId);

    void opPromise.then(async (res) => {
      if (!isLatestStackOperationSeq(seq)) return;
      setBusyAction(null);
      if (!res.ok) {
        setMasterPowerOn(!next);
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
        return;
      }
      const topoRes = await dashboardGetTopology();
      if (isLatestStackOperationSeq(seq) && topoRes.ok) {
        syncFromTopology(topoRes.data);
        bumpStackRevision();
      }
    });
  };

  const handleReapply = () => {
    setBusyAction('reapply');
    void dashboardReapplyAll().then((res) => {
      setBusyAction(null);
      if (res.ok) {
        syncFromTopology(res.data.topology);
        bumpStackRevision();
        addToast({
          tone: 'success',
          title: t('header.reapply'),
          description: res.data.message || t('toast.reapplySuccess'),
        });
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    });
  };

  const handleReload = () => {
    setBusyAction('reload');
    void dashboardReloadAll().then((res) => {
      setBusyAction(null);
      if (res.ok) {
        syncFromTopology(res.data.topology);
        bumpStackRevision();
        addToast({
          tone: 'success',
          title: t('header.reload'),
          description: res.data.message || t('toast.reloadSuccess'),
        });
      } else {
        addToast({
          tone: 'error',
          title: res.error.code,
          description: res.error.message,
        });
      }
    });
  };

  return (
    <div
      data-testid="app-page-header"
      data-sidebar-mode={effectiveMode}
      className={[
        'sticky top-0 z-20 flex h-[var(--page-header-height)] w-full shrink-0 items-center justify-between gap-3 border-b border-border-subtle bg-surface px-4',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      {/* Left: 16px SemiBold Page Title or SVG Breadcrumbs (never ASCII <- or >) */}
      <div className="flex min-w-0 items-center gap-2">
        {resolvedBreadcrumbs && resolvedBreadcrumbs.length > 0 ? (
          <nav aria-label="Breadcrumb" className="flex min-w-0 items-center gap-1.5">
            {resolvedBreadcrumbs.map((crumb, index) => {
              const isLast = index === resolvedBreadcrumbs.length - 1;
              return (
                <span key={crumb.label} className="inline-flex items-center gap-1.5">
                  {index === 0 && crumb.onClick ? (
                    <button
                      type="button"
                      onClick={crumb.onClick}
                      className="inline-flex items-center gap-1 rounded-[var(--radius-chip)] px-1 py-0.5 text-sm font-medium text-muted hover:bg-hover hover:text-primary cursor-pointer"
                    >
                      <ArrowLeft
                        className="rtl-mirror h-4 w-4 rtl:rotate-180"
                        strokeWidth={1.5}
                        aria-hidden="true"
                      />
                      <span>{crumb.label}</span>
                    </button>
                  ) : isLast ? (
                    <h1 className="truncate text-base leading-6 font-semibold tracking-[-0.01em] text-primary">
                      {crumb.label}
                    </h1>
                  ) : (
                    <button
                      type="button"
                      onClick={crumb.onClick}
                      className="text-sm font-medium text-muted hover:text-primary cursor-pointer"
                    >
                      {crumb.label}
                    </button>
                  )}

                  {!isLast ? (
                    <ChevronRight
                      className="rtl-mirror h-3.5 w-3.5 shrink-0 text-muted rtl:rotate-180"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                  ) : null}
                </span>
              );
            })}
          </nav>
        ) : (
          <h1 className="truncate text-base leading-6 font-semibold tracking-[-0.01em] text-primary">
            {resolvedTitle}
          </h1>
        )}
      </div>

      {/* Right: Split Master Stack Control (sibling GroupLink + standalone Switch) + global controls */}
      <div className="flex shrink-0 items-center gap-2">
        <div
          data-testid="master-stack-control"
          className="inline-flex h-7 items-center gap-2 rounded-[var(--radius-control)] border border-border-strong bg-elevated px-2"
        >
          <button
            type="button"
            data-testid="group-link-btn"
            aria-label={t('header.openStartupGroups')}
            onClick={() => setActiveRoute('startup-groups')}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-chip)] px-1 py-0.5 text-xs leading-4 font-medium text-primary hover:bg-hover cursor-pointer"
          >
            <span
              aria-hidden="true"
              className={[
                'h-2 w-2 shrink-0 rounded-full',
                masterPowerOn ? 'bg-running-dot' : 'bg-muted',
              ].join(' ')}
            />
            <span className="max-w-[120px] truncate">{activeGroup.name}</span>
          </button>

          <Switch
            checked={masterPowerOn}
            onCheckedChange={handleMasterPowerToggle}
            label={t('header.masterStackToggle')}
            data-testid="master-power-switch"
          />
        </div>

        {!isNarrow ? (
          <>
            <Button
              variant="destructive"
              size="sm"
              onClick={stopAllServices}
              disabled={!masterPowerOn}
            >
              <Square className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('header.stopAll')}</span>
            </Button>

            <Button
              variant="outline"
              size="sm"
              onClick={handleReapply}
              disabled={busyAction !== null}
            >
              <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span className="hidden lg:inline">{t('header.reapply')}</span>
            </Button>

            <Button
              variant="outline"
              size="sm"
              onClick={handleReload}
              disabled={busyAction !== null}
              aria-label={t('header.reload')}
            >
              <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span className="hidden lg:inline">{t('header.reload')}</span>
            </Button>

            <span
              aria-hidden="true"
              className="mx-0.5 h-4 w-px shrink-0 bg-border-subtle"
            />

            <Button
              variant="outline"
              size="sm"
              aria-pressed={activeDrawer === 'terminal'}
              onClick={() => toggleDrawer('terminal')}
              className={
                activeDrawer === 'terminal' ? 'border-brand-accent bg-brand-wash' : ''
              }
            >
              <Terminal className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('header.terminal')}</span>
              <MonoChip asKbd className="hidden xl:inline-flex">
                Ctrl+J
              </MonoChip>
            </Button>

            <Button
              variant="outline"
              size="sm"
              aria-pressed={activeDrawer === 'toolbox'}
              onClick={() => toggleDrawer('toolbox')}
              className={
                activeDrawer === 'toolbox' ? 'border-brand-accent bg-brand-wash' : ''
              }
            >
              <Wrench className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('header.toolbox')}</span>
              <MonoChip asKbd className="hidden xl:inline-flex">
                Ctrl+Shift+T
              </MonoChip>
            </Button>
          </>
        ) : (
          <div className="relative flex items-center gap-1.5">
            <Button
              variant="outline"
              size="icon"
              aria-label={t('header.reload')}
              title={t('header.reload')}
              onClick={handleReload}
            >
              <RefreshCw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
            </Button>

            <Button
              variant="outline"
              size="icon"
              aria-label={t('header.moreActions')}
              aria-expanded={overflowOpen}
              onClick={() => setOverflowOpen((prev) => !prev)}
            >
              <MoreHorizontal className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
            </Button>

            {overflowOpen ? (
              <div
                role="menu"
                className="absolute end-0 top-9 z-30 flex min-w-[180px] flex-col gap-1 rounded-[var(--radius-control)] border border-border-subtle bg-elevated p-1.5 shadow-[var(--shadow-overlay)]"
              >
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    stopAllServices();
                    setOverflowOpen(false);
                  }}
                  className="flex items-center gap-2 rounded-[var(--radius-chip)] px-2.5 py-1.5 text-start text-xs font-medium text-error-text hover:bg-error-bg cursor-pointer"
                >
                  <Square className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('header.stopAll')}</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    handleReapply();
                    setOverflowOpen(false);
                  }}
                  className="flex items-center gap-2 rounded-[var(--radius-chip)] px-2.5 py-1.5 text-start text-xs font-medium text-primary hover:bg-hover cursor-pointer"
                >
                  <RotateCcw className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('header.reapply')}</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    toggleDrawer('terminal');
                    setOverflowOpen(false);
                  }}
                  className="flex items-center gap-2 rounded-[var(--radius-chip)] px-2.5 py-1.5 text-start text-xs font-medium text-primary hover:bg-hover cursor-pointer"
                >
                  <Terminal className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('header.terminal')}</span>
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    toggleDrawer('toolbox');
                    setOverflowOpen(false);
                  }}
                  className="flex items-center gap-2 rounded-[var(--radius-chip)] px-2.5 py-1.5 text-start text-xs font-medium text-primary hover:bg-hover cursor-pointer"
                >
                  <Wrench className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('header.toolbox')}</span>
                </button>
              </div>
            ) : null}
          </div>
        )}
      </div>
    </div>
  );
}
