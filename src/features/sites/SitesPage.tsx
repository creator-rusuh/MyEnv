import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  ExternalLink,
  FolderPlus,
  GitBranch,
  LayoutGrid,
  List,
  Plus,
  Search,
  SlidersHorizontal,
  Star,
  Terminal,
  Trash2,
  X,
} from 'lucide-react';
import { AlertBanner } from '@/components/ui/AlertBanner';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Input } from '@/components/ui/Input';
import { ModalBase } from '@/components/ui/ModalBase';
import { MonoChip } from '@/components/ui/MonoChip';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { NewSiteModal } from '@/features/sites/NewSiteModal';
import { SiteDetailPage } from '@/features/sites/SiteDetailPage';
import { isTauriRuntime } from '@/lib/ipc';
import {
  getPreviewParkedDirsSync,
  getPreviewSitesSync,
  sitesDelete,
  sitesList,
  sitesParkDir,
  sitesUnparkDir,
  sitesUpdate,
  type SiteRecord,
} from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore } from '@/stores/useAppStore';

type ViewMode = 'grid' | 'list';

const FRAMEWORK_FILTERS = [
  'all',
  'laravel',
  'wordpress',
  'vite',
  'nextjs',
  'node',
  'php',
  'static',
] as const;

type FrameworkFilter = (typeof FRAMEWORK_FILTERS)[number];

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

export function SitesPage() {
  const { t } = useI18n();
  const addToast = useAppStore((s) => s.addToast);
  const setSiteCount = useAppStore((s) => s.setSiteCount);
  const selectedSiteId = useAppStore((s) => s.selectedSiteId);
  const openSiteDetail = useAppStore((s) => s.openSiteDetail);
  const closeSiteDetail = useAppStore((s) => s.closeSiteDetail);
  const toggleDrawer = useAppStore((s) => s.toggleDrawer);
  const appendTerminalLine = useAppStore((s) => s.appendTerminalLine);

  const [sites, setSites] = useState<SiteRecord[]>(() =>
    isTauriRuntime() ? [] : getPreviewSitesSync(),
  );
  const [parkedDirs, setParkedDirs] = useState<string[]>(() =>
    isTauriRuntime() ? [] : getPreviewParkedDirsSync(),
  );
  const [loading, setLoading] = useState<boolean>(() => isTauriRuntime());
  const [loadError, setLoadError] = useState<string | null>(null);

  const [searchQuery, setSearchQuery] = useState('');
  const [frameworkFilter, setFrameworkFilter] = useState<FrameworkFilter>('all');
  const [favoritesOnly, setFavoritesOnly] = useState(false);
  const [viewMode, setViewMode] = useState<ViewMode>('grid');

  const [parkInput, setParkInput] = useState('');
  const [parkingBusy, setParkingBusy] = useState(false);
  const [newSiteModalOpen, setNewSiteModalOpen] = useState(false);
  const [sitePendingDelete, setSitePendingDelete] = useState<SiteRecord | null>(null);
  const [deleting, setDeleting] = useState(false);

  const listScrollRef = useRef<HTMLDivElement | null>(null);

  const loadSites = useCallback(async () => {
    setLoadError(null);
    const res = await sitesList();
    if (res.ok) {
      setSites(res.data);
      setSiteCount(res.data.length);
      const discoveredParks = Array.from(
        new Set(
          res.data
            .map((s) => s.parkedFromDir)
            .filter((dir): dir is string => Boolean(dir && dir.trim())),
        ),
      );
      if (discoveredParks.length > 0) {
        setParkedDirs((prev) => Array.from(new Set([...prev, ...discoveredParks])));
      }
    } else {
      setLoadError(`${res.error.code}: ${res.error.message}`);
    }
    setLoading(false);
  }, [setSiteCount]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      setSiteCount(sites.length);
      return;
    }
    void loadSites();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [loadSites]);

  const selectedSite = useMemo(
    () => (selectedSiteId ? (sites.find((s) => s.id === selectedSiteId) ?? null) : null),
    [sites, selectedSiteId],
  );

  const filteredSites = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return sites.filter((site) => {
      if (favoritesOnly && !site.isFavorite) return false;
      if (frameworkFilter !== 'all' && site.framework.toLowerCase() !== frameworkFilter) {
        return false;
      }
      if (!q) return true;
      return (
        site.domain.toLowerCase().includes(q) ||
        site.rootPath.toLowerCase().includes(q) ||
        site.framework.toLowerCase().includes(q) ||
        (site.gitBranch ?? '').toLowerCase().includes(q)
      );
    });
  }, [sites, searchQuery, frameworkFilter, favoritesOnly]);

  const rowVirtualizer = useVirtualizer({
    count: viewMode === 'list' ? filteredSites.length : 0,
    getScrollElement: () => listScrollRef.current,
    estimateSize: () => 74,
    overscan: 8,
    initialRect: { width: 960, height: 520 },
  });

  const handleToggleFavorite = async (site: SiteRecord) => {
    const nextFav = !site.isFavorite;
    setSites((prev) =>
      prev.map((item) => (item.id === site.id ? { ...item, isFavorite: nextFav } : item)),
    );
    const res = await sitesUpdate({ id: site.id, isFavorite: nextFav });
    if (res.ok) {
      setSites((prev) => prev.map((item) => (item.id === site.id ? res.data.site : item)));
    } else {
      setSites((prev) =>
        prev.map((item) => (item.id === site.id ? { ...item, isFavorite: !nextFav } : item)),
      );
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
    }
  };

  const handleParkFolder = async (event: FormEvent) => {
    event.preventDefault();
    const dir = parkInput.trim();
    if (!dir) return;
    setParkingBusy(true);
    const res = await sitesParkDir(dir);
    setParkingBusy(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setParkInput('');
    setParkedDirs((prev) =>
      prev.some((d) => d.toLowerCase() === res.data.directory.toLowerCase())
        ? prev
        : [...prev, res.data.directory],
    );
    await loadSites();
    addToast({
      tone: 'success',
      title: t('sites.parkedSuccessTitle'),
      description: t('sites.parkedSuccessDesc', {
        count: res.data.discoveredCount,
        dir: res.data.directory,
      }),
    });
  };

  const handleUnparkFolder = async (dir: string) => {
    setParkingBusy(true);
    const res = await sitesUnparkDir(dir);
    setParkingBusy(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setParkedDirs((prev) => prev.filter((d) => d.toLowerCase() !== dir.toLowerCase()));
    await loadSites();
    addToast({
      tone: 'success',
      title: t('sites.unparkSuccessTitle'),
      description: t('sites.unparkSuccessDesc', { count: res.data, dir }),
    });
  };

  const handleConfirmDelete = async () => {
    if (!sitePendingDelete) return;
    const target = sitePendingDelete;
    setDeleting(true);
    const res = await sitesDelete(target.id);
    setDeleting(false);
    if (!res.ok) {
      addToast({ tone: 'error', title: res.error.code, description: res.error.message });
      return;
    }
    setSites((prev) => {
      const next = prev.filter((s) => s.id !== target.id);
      setSiteCount(next.length);
      return next;
    });
    setSitePendingDelete(null);
    addToast({
      tone: 'success',
      title: t('sites.deletedToastTitle'),
      description: t('sites.deletedToastDesc', { domain: target.domain }),
    });
  };

  const handleOpenTerminal = (site: SiteRecord) => {
    appendTerminalLine(`PS ${site.rootPath}> `);
    toggleDrawer('terminal');
  };

  const handleOpenBrowser = (site: SiteRecord) => {
    const url = `${site.sslEnabled ? 'https' : 'http'}://${site.domain}`;
    window.open(url, '_blank', 'noopener,noreferrer');
  };

  const resetFilters = () => {
    setSearchQuery('');
    setFrameworkFilter('all');
    setFavoritesOnly(false);
  };

  if (selectedSite) {
    return (
      <SiteDetailPage
        site={selectedSite}
        onBack={() => closeSiteDetail()}
        onSiteUpdated={(updated) => {
          setSites((prev) => prev.map((s) => (s.id === updated.id ? updated : s)));
        }}
      />
    );
  }

  return (
    <div data-testid="sites-page" className="mx-auto flex w-full max-w-[1360px] flex-col gap-4 p-4">
      {/* Header Toolbar */}
      <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t('sites.title')}
              </h2>
              <Badge tone="info" dot={false}>
                {sites.length} .test
              </Badge>
            </div>
            <p className="text-xs leading-4 text-muted">{t('sites.subtitle')}</p>
          </div>

          <Button
            variant="primary"
            size="md"
            data-testid="sites-new-project-btn"
            onClick={() => setNewSiteModalOpen(true)}
          >
            <Plus className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('sites.newProject')}</span>
          </Button>
        </div>

        {/* Search, Favorites & View Mode Toolbar */}
        <div className="mt-4 flex flex-wrap items-center gap-2.5">
          <search className="relative flex-1 min-w-[220px]">
            <Search
              className="pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted"
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <input
              type="search"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              aria-label={t('sites.searchLabel')}
              placeholder={t('sites.searchPlaceholder')}
              data-testid="sites-search-input"
              className="h-9 w-full rounded-[var(--radius-control)] border border-border-strong bg-surface ps-9 pe-3 text-[13px] text-primary placeholder:text-muted focus:border-brand-accent"
            />
          </search>

          <Button
            variant="outline"
            size="md"
            aria-pressed={favoritesOnly}
            data-testid="sites-favorites-toggle"
            onClick={() => setFavoritesOnly((prev) => !prev)}
            className={favoritesOnly ? 'border-brand-accent bg-brand-wash text-primary' : ''}
          >
            <Star
              className={[
                'h-3.5 w-3.5',
                favoritesOnly ? 'fill-favorite text-favorite' : 'text-muted',
              ].join(' ')}
              strokeWidth={1.5}
              aria-hidden="true"
            />
            <span>{t('sites.favoritesOnly')}</span>
          </Button>

          <div
            role="group"
            aria-label="Sites layout view"
            className="inline-flex rounded-[var(--radius-control)] border border-border-strong bg-subtle p-0.5"
          >
            <button
              type="button"
              aria-pressed={viewMode === 'grid'}
              aria-label={t('sites.viewGrid')}
              data-testid="sites-view-grid-btn"
              onClick={() => setViewMode('grid')}
              className={[
                'inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-chip)] px-2.5 text-xs font-medium cursor-pointer',
                viewMode === 'grid'
                  ? 'bg-elevated text-primary shadow-[var(--shadow-card)]'
                  : 'text-muted hover:text-primary',
              ].join(' ')}
            >
              <LayoutGrid className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span className="hidden sm:inline">{t('sites.viewGrid')}</span>
            </button>
            <button
              type="button"
              aria-pressed={viewMode === 'list'}
              aria-label={t('sites.viewList')}
              data-testid="sites-view-list-btn"
              onClick={() => setViewMode('list')}
              className={[
                'inline-flex h-7 items-center gap-1.5 rounded-[var(--radius-chip)] px-2.5 text-xs font-medium cursor-pointer',
                viewMode === 'list'
                  ? 'bg-elevated text-primary shadow-[var(--shadow-card)]'
                  : 'text-muted hover:text-primary',
              ].join(' ')}
            >
              <List className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span className="hidden sm:inline">{t('sites.viewList')}</span>
            </button>
          </div>
        </div>

        {/* Framework Filter Pills */}
        <div
          role="group"
          aria-label="Filter by framework"
          className="mt-3 flex flex-wrap items-center gap-1.5"
        >
          {FRAMEWORK_FILTERS.map((fw) => {
            const active = frameworkFilter === fw;
            return (
              <button
                key={fw}
                type="button"
                aria-pressed={active}
                data-testid={`sites-fw-filter-${fw}`}
                onClick={() => setFrameworkFilter(fw)}
                className={[
                  'rounded-[var(--radius-pill)] border px-2.5 py-1 text-xs font-medium cursor-pointer',
                  'transition-colors duration-150 ease-[var(--ease-standard)]',
                  active
                    ? 'border-brand-accent bg-brand-wash font-semibold text-primary'
                    : 'border-border-subtle bg-subtle text-muted hover:bg-hover hover:text-primary',
                ].join(' ')}
              >
                {fw === 'all' ? t('sites.filterAll') : fw}
              </button>
            );
          })}
        </div>
      </section>

      {/* Folder Park Bar */}
      <section
        data-testid="sites-folder-park-panel"
        className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
      >
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0">
            <h3 className="text-[13px] font-semibold text-primary">
              {t('sites.parkedFoldersTitle')}
            </h3>
            <p className="text-xs text-muted">{t('sites.parkedFoldersDesc')}</p>
          </div>

          <form
            onSubmit={(e) => void handleParkFolder(e)}
            className="flex flex-wrap items-center gap-2"
          >
            <Input
              value={parkInput}
              onChange={(e) => setParkInput(e.target.value)}
              aria-label={t('sites.parkedInputLabel')}
              placeholder={t('sites.parkedInputPlaceholder')}
              spellCheck={false}
              autoCorrect="off"
              autoCapitalize="none"
              data-testid="sites-park-dir-input"
              wrapperClassName="min-w-[240px]"
            />
            <Button
              type="submit"
              variant="outline"
              size="md"
              disabled={parkingBusy || !parkInput.trim()}
              data-testid="sites-park-dir-btn"
            >
              <FolderPlus className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
              <span>{t('sites.addParkedFolder')}</span>
            </Button>
          </form>
        </div>

        {parkedDirs.length > 0 ? (
          <div className="mt-3 flex flex-wrap items-center gap-2">
            {parkedDirs.map((dir) => (
              <div
                key={dir}
                className="inline-flex items-center gap-1.5 rounded-[var(--radius-control)] border border-border-subtle bg-subtle ps-2.5 pe-1 py-1 text-xs"
              >
                <span className="font-mono-ops text-primary">
                  <bdi dir="ltr">{dir}</bdi>
                </span>
                <button
                  type="button"
                  disabled={parkingBusy}
                  aria-label={`${t('sites.unparkFolder')} ${dir}`}
                  onClick={() => {
                    void handleUnparkFolder(dir);
                  }}
                  className="inline-flex items-center gap-1 rounded-[var(--radius-chip)] px-1.5 py-0.5 text-xs font-medium text-muted hover:bg-hover hover:text-error-text cursor-pointer"
                >
                  <X className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                  <span>{t('sites.unparkFolder')}</span>
                </button>
              </div>
            ))}
          </div>
        ) : null}
      </section>

      {/* Error State */}
      {loadError ? (
        <AlertBanner
          tone="error"
          title={t('sites.errorTitle')}
          description={loadError}
          action={
            <Button
              variant="outline"
              size="sm"
              onClick={() => {
                setLoading(true);
                void loadSites();
              }}
            >
              {t('sites.retry')}
            </Button>
          }
        />
      ) : null}

      {/* Loading Skeleton (Zero-CLS) */}
      {loading && sites.length === 0 ? (
        <div
          aria-busy="true"
          data-testid="sites-loading-skeleton"
          className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3"
        >
          {[0, 1, 2].map((idx) => (
            <div
              key={idx}
              className="h-40 animate-pulse rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4"
            >
              <div className="h-4 w-36 rounded bg-subtle" />
              <div className="mt-3 h-3 w-52 rounded bg-subtle" />
              <div className="mt-6 h-7 w-full rounded bg-subtle" />
            </div>
          ))}
          <p className="col-span-full text-xs text-muted">{t('sites.loading')}</p>
        </div>
      ) : null}

      {/* First-Run Empty State */}
      {!loading && sites.length === 0 ? (
        <section
          data-testid="sites-empty-first-run"
          className="flex flex-col items-center justify-center gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-8 text-center shadow-[var(--shadow-card)]"
        >
          <h3 className="text-[15px] font-semibold text-primary">
            {t('sites.emptyFirstRunTitle')}
          </h3>
          <p className="max-w-[48ch] text-xs leading-5 text-muted">
            {t('sites.emptyFirstRunDesc')}
          </p>
          <Button variant="primary" size="md" onClick={() => setNewSiteModalOpen(true)}>
            <Plus className="h-4 w-4" strokeWidth={1.5} aria-hidden="true" />
            <span>{t('sites.newProject')}</span>
          </Button>
        </section>
      ) : null}

      {/* Filtered-Empty State */}
      {!loading && sites.length > 0 && filteredSites.length === 0 ? (
        <section
          data-testid="sites-empty-filtered"
          className="flex flex-col items-center justify-center gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-8 text-center shadow-[var(--shadow-card)]"
        >
          <h3 className="text-[15px] font-semibold text-primary">
            {t('sites.emptyFilteredTitle')}
          </h3>
          <p className="max-w-[48ch] text-xs leading-5 text-muted">
            {t('sites.emptyFilteredDesc')}
          </p>
          <Button variant="outline" size="sm" onClick={resetFilters}>
            {t('sites.resetFilters')}
          </Button>
        </section>
      ) : null}

      {/* GRID VIEW (3-column) */}
      {!loading && filteredSites.length > 0 && viewMode === 'grid' ? (
        <div
          data-testid="sites-grid-view"
          className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3"
        >
          {filteredSites.map((site) => (
            <article
              key={site.id}
              data-testid={`site-card-${site.id}`}
              className="flex flex-col justify-between gap-3 rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]"
            >
              <div className="space-y-2.5">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2.5">
                    <VendorTile vendor={frameworkToVendor(site.framework)} size={32} />
                    <div className="min-w-0">
                      <button
                        type="button"
                        onClick={() => openSiteDetail(site.id, site.domain)}
                        className="truncate text-start text-[13px] font-semibold text-brand-text hover:underline cursor-pointer"
                      >
                        <bdi dir="ltr">
                          {site.sslEnabled ? 'https://' : 'http://'}
                          {site.domain}
                        </bdi>
                      </button>
                      <p className="font-mono-ops truncate text-xs text-muted">
                        <bdi dir="ltr">{site.rootPath}</bdi>
                      </p>
                    </div>
                  </div>

                  <button
                    type="button"
                    aria-pressed={site.isFavorite}
                    aria-label={
                      site.isFavorite
                        ? t('sites.favoriteRemove', { domain: site.domain })
                        : t('sites.favoriteAdd', { domain: site.domain })
                    }
                    onClick={() => {
                      void handleToggleFavorite(site);
                    }}
                    className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--radius-control)] hover:bg-hover cursor-pointer"
                  >
                    <Star
                      className={[
                        'h-4 w-4',
                        site.isFavorite ? 'fill-favorite text-favorite' : 'text-muted',
                      ].join(' ')}
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                  </button>
                </div>

                <div className="flex flex-wrap items-center gap-1.5">
                  <Badge tone={site.enabled ? 'running' : 'neutral'}>
                    {site.enabled ? t('dashboard.statusRunning') : t('dashboard.statusStopped')}
                  </Badge>
                  {site.phpVersion ? <MonoChip>PHP {site.phpVersion}</MonoChip> : null}
                  {site.nodeVersion ? <MonoChip>Node {site.nodeVersion}</MonoChip> : null}
                  {site.gitBranch ? (
                    <MonoChip>
                      <span className="inline-flex items-center gap-1">
                        <GitBranch className="h-3 w-3" strokeWidth={1.5} aria-hidden="true" />
                        <span>{site.gitBranch}</span>
                      </span>
                    </MonoChip>
                  ) : null}
                  {site.activeProcessCount > 0 ? (
                    <Badge tone="info" dot={false}>
                      {t('sites.workersActive', { count: site.activeProcessCount })}
                    </Badge>
                  ) : null}
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border-subtle pt-3">
                <span className="font-mono-ops text-xs text-muted">
                  <bdi dir="ltr">
                    {formatBytesMb(site.memoryBytes)} · {site.cpuPercent.toFixed(1)}% CPU
                  </bdi>
                </span>

                <div className="flex items-center gap-1">
                  <Button
                    variant="outline"
                    size="icon"
                    aria-label={`${t('sites.openSite')} ${site.domain}`}
                    title={t('sites.openSite')}
                    onClick={() => handleOpenBrowser(site)}
                  >
                    <ExternalLink className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    data-testid={`site-detail-btn-${site.id}`}
                    onClick={() => openSiteDetail(site.id, site.domain)}
                  >
                    <SlidersHorizontal
                      className="h-3.5 w-3.5"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                    <span>{t('sites.detail')}</span>
                  </Button>
                  <Button
                    variant="outline"
                    size="icon"
                    aria-label={`${t('sites.terminal')} ${site.domain}`}
                    title={t('sites.terminal')}
                    onClick={() => handleOpenTerminal(site)}
                  >
                    <Terminal className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    aria-label={`${t('sites.delete')} ${site.domain}`}
                    title={t('sites.delete')}
                    onClick={() => setSitePendingDelete(site)}
                  >
                    <Trash2
                      className="h-3.5 w-3.5 text-error-text"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                  </Button>
                </div>
              </div>
            </article>
          ))}
        </div>
      ) : null}

      {/* VIRTUALIZED LIST VIEW (@tanstack/react-virtual for 150+ sites) */}
      {!loading && filteredSites.length > 0 && viewMode === 'list' ? (
        <section
          data-testid="sites-list-view"
          className="overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-surface shadow-[var(--shadow-card)]"
        >
          <div
            ref={listScrollRef}
            tabIndex={0}
            role="region"
            aria-label={t('sites.title')}
            className="max-h-[540px] overflow-y-auto"
          >
            <div
              style={{
                height: `${rowVirtualizer.getTotalSize()}px`,
                width: '100%',
                position: 'relative',
              }}
            >
              {rowVirtualizer.getVirtualItems().map((virtualRow) => {
                const site = filteredSites[virtualRow.index];
                if (!site) return null;
                return (
                  <div
                    key={site.id}
                    data-index={virtualRow.index}
                    data-testid={`site-list-row-${site.id}`}
                    style={{
                      position: 'absolute',
                      top: 0,
                      insetInlineStart: 0,
                      width: '100%',
                      height: `${virtualRow.size}px`,
                      transform: `translateY(${virtualRow.start}px)`,
                    }}
                    className="flex items-center justify-between gap-3 border-b border-border-subtle px-4 hover:bg-hover"
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-3">
                      <button
                        type="button"
                        aria-pressed={site.isFavorite}
                        aria-label={
                          site.isFavorite
                            ? t('sites.favoriteRemove', { domain: site.domain })
                            : t('sites.favoriteAdd', { domain: site.domain })
                        }
                        onClick={() => {
                          void handleToggleFavorite(site);
                        }}
                        className="inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--radius-control)] hover:bg-subtle cursor-pointer"
                      >
                        <Star
                          className={[
                            'h-4 w-4',
                            site.isFavorite ? 'fill-favorite text-favorite' : 'text-muted',
                          ].join(' ')}
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                      </button>

                      <VendorTile vendor={frameworkToVendor(site.framework)} size={32} />

                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <button
                            type="button"
                            onClick={() => openSiteDetail(site.id, site.domain)}
                            className="truncate text-[13px] font-semibold text-brand-text hover:underline cursor-pointer"
                          >
                            <bdi dir="ltr">
                              {site.sslEnabled ? 'https://' : 'http://'}
                              {site.domain}
                            </bdi>
                          </button>
                          {site.phpVersion ? <MonoChip>PHP {site.phpVersion}</MonoChip> : null}
                          {site.nodeVersion ? <MonoChip>Node {site.nodeVersion}</MonoChip> : null}
                        </div>
                        <p className="font-mono-ops truncate text-xs text-muted">
                          <bdi dir="ltr">{site.rootPath}</bdi>
                        </p>
                      </div>
                    </div>

                    <span className="font-mono-ops hidden shrink-0 text-xs text-muted md:inline">
                      <bdi dir="ltr">
                        {formatBytesMb(site.memoryBytes)} · {site.cpuPercent.toFixed(1)}% CPU
                      </bdi>
                    </span>

                    <div className="flex shrink-0 items-center gap-1.5">
                      <Button
                        variant="outline"
                        size="icon"
                        aria-label={`${t('sites.openSite')} ${site.domain}`}
                        onClick={() => handleOpenBrowser(site)}
                      >
                        <ExternalLink
                          className="h-3.5 w-3.5"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                      </Button>
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => openSiteDetail(site.id, site.domain)}
                      >
                        {t('sites.detail')}
                      </Button>
                      <Button
                        variant="outline"
                        size="icon"
                        aria-label={`${t('sites.terminal')} ${site.domain}`}
                        onClick={() => handleOpenTerminal(site)}
                      >
                        <Terminal className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`${t('sites.delete')} ${site.domain}`}
                        onClick={() => setSitePendingDelete(site)}
                      >
                        <Trash2
                          className="h-3.5 w-3.5 text-error-text"
                          strokeWidth={1.5}
                          aria-hidden="true"
                        />
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </section>
      ) : null}

      {/* New Project Modal (41) */}
      <NewSiteModal
        open={newSiteModalOpen}
        onClose={() => setNewSiteModalOpen(false)}
        onCreated={(created) => {
          setSites((prev) => {
            const next = [created, ...prev];
            setSiteCount(next.length);
            return next;
          });
        }}
      />

      {/* Delete Site Confirmation Modal */}
      <ModalBase
        open={Boolean(sitePendingDelete)}
        onClose={() => setSitePendingDelete(null)}
        title={t('sites.deleteModalTitle')}
        description={
          sitePendingDelete
            ? t('sites.deleteModalDesc', { domain: sitePendingDelete.domain })
            : undefined
        }
        size="sm"
        footer={
          <>
            <Button
              variant="outline"
              disabled={deleting}
              onClick={() => setSitePendingDelete(null)}
            >
              {t('modal.cancel')}
            </Button>
            <Button
              variant="destructive"
              disabled={deleting}
              onClick={() => {
                void handleConfirmDelete();
              }}
            >
              {t('sites.deleteConfirm')}
            </Button>
          </>
        }
      >
        {sitePendingDelete ? (
          <div className="rounded-[var(--radius-control)] border border-border-subtle bg-subtle p-3 text-xs">
            <p className="font-semibold text-primary">
              <bdi dir="ltr">{sitePendingDelete.domain}</bdi>
            </p>
            <p className="font-mono-ops mt-1 text-muted">
              <bdi dir="ltr">{sitePendingDelete.rootPath}</bdi>
            </p>
          </div>
        ) : null}
      </ModalBase>
    </div>
  );
}
