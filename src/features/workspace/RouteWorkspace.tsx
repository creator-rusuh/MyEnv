import { Suspense, lazy, useEffect, useState } from 'react';
import { Badge } from '@/components/ui/Badge';
import { CodeWellDark } from '@/components/ui/CodeWellDark';
import { MonoChip } from '@/components/ui/MonoChip';
import { Switch } from '@/components/ui/Switch';
import { Tabs } from '@/components/ui/Tabs';
import { VendorTile, type VendorKey } from '@/components/ui/VendorTile';
import { DashboardPage } from '@/features/dashboard/DashboardPage';
import { trayGetState, traySetStyle, type TrayStyleMode } from '@/lib/phase3Ipc';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type AppRoute } from '@/stores/useAppStore';

const LazyServicesPage = lazy(() =>
  import('@/features/services/ServicesPage').then((mod) => ({
    default: mod.ServicesPage,
  })),
);

const LazySitesPage = lazy(() =>
  import('@/features/sites/SitesPage').then((mod) => ({
    default: mod.SitesPage,
  })),
);

const LazyStartupGroupsPage = lazy(() =>
  import('@/features/startup-groups/StartupGroupsPage').then((mod) => ({
    default: mod.StartupGroupsPage,
  })),
);

const LazyEnvironmentPage = lazy(() =>
  import('@/features/environment/EnvironmentPage').then((mod) => ({
    default: mod.EnvironmentPage,
  })),
);

const LazyDatabasesPage = lazy(() =>
  import('@/features/databases/DatabasesPage').then((mod) => ({
    default: mod.DatabasesPage,
  })),
);

const LazyNetworkPage = lazy(() =>
  import('@/features/network/NetworkPage').then((mod) => ({
    default: mod.NetworkPage,
  })),
);

const ROUTE_VENDORS: Record<Exclude<AppRoute, 'dashboard'>, VendorKey[]> = {
  'startup-groups': ['nginx', 'php', 'mysql', 'redis'],
  sites: ['laravel', 'nextjs', 'vite', 'wordpress'],
  services: ['nginx', 'apache', 'caddy', 'php', 'nodejs', 'frankenphp'],
  databases: ['mysql', 'mariadb', 'postgresql', 'sqlite', 'mongodb', 'qdrant'],
  network: ['cloudflare', 'dns', 'proxy', 'localca'],
  environment: ['composer', 'php', 'nodejs'],
  debug: ['mailpit', 'php', 'mysql'],
  cron: ['laravel', 'nodejs'],
  'ai-mcp': ['claude', 'antigravity', 'cursor', 'codex', 'gemini', 'ollama', 'llamacpp'],
  settings: ['localca', 'dns'],
};

const ROUTE_TITLE_KEYS: Record<Exclude<AppRoute, 'dashboard'>, string> = {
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

export function RouteWorkspace() {
  const { t } = useI18n();
  const activeRoute = useAppStore((s) => s.activeRoute);
  const theme = useAppStore((s) => s.theme);
  const toggleTheme = useAppStore((s) => s.toggleTheme);
  const language = useAppStore((s) => s.language);
  const toggleLanguage = useAppStore((s) => s.toggleLanguage);
  const reduceMotion = useAppStore((s) => s.reduceMotion);
  const setReduceMotion = useAppStore((s) => s.setReduceMotion);
  const addToast = useAppStore((s) => s.addToast);

  const [debugTab, setDebugTab] = useState('logs');
  const [trayStyle, setTrayStyle] = useState<TrayStyleMode>('classic');
  const [trayBusy, setTrayBusy] = useState(false);

  useEffect(() => {
    if (activeRoute !== 'settings') return;
    let active = true;
    void trayGetState().then((res) => {
      if (active && res.ok) {
        setTrayStyle(res.data.style);
      }
    });
    return () => {
      active = false;
    };
  }, [activeRoute]);

  const handleTrayStyleChange = async (nextStyle: TrayStyleMode) => {
    if (nextStyle === trayStyle) return;
    setTrayBusy(true);
    const res = await traySetStyle(nextStyle);
    setTrayBusy(false);
    if (res.ok) {
      setTrayStyle(res.data.style);
      addToast({
        tone: 'success',
        title: t('tray.styleUpdatedTitle'),
        description:
          nextStyle === 'classic' ? t('tray.modeClassic') : t('tray.modeModern'),
      });
    } else {
      addToast({
        tone: 'error',
        title: res.error.code,
        description: res.error.message,
      });
    }
  };

  if (activeRoute === 'dashboard') {
    return <DashboardPage />;
  }

  if (activeRoute === 'sites') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('sites.loading')}
            </div>
          </div>
        }
      >
        <LazySitesPage />
      </Suspense>
    );
  }

  if (activeRoute === 'startup-groups') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('startupGroups.title')}
            </div>
          </div>
        }
      >
        <LazyStartupGroupsPage />
      </Suspense>
    );
  }

  if (activeRoute === 'services') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('services.loading')}
            </div>
          </div>
        }
      >
        <LazyServicesPage />
      </Suspense>
    );
  }

  if (activeRoute === 'environment') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('environment.loading')}
            </div>
          </div>
        }
      >
        <LazyEnvironmentPage />
      </Suspense>
    );
  }

  if (activeRoute === 'databases') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('databases.loading')}
            </div>
          </div>
        }
      >
        <LazyDatabasesPage />
      </Suspense>
    );
  }

  if (activeRoute === 'network') {
    return (
      <Suspense
        fallback={
          <div className="mx-auto max-w-[1360px] p-4">
            <div className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-6 text-xs text-muted">
              {t('network.loading')}
            </div>
          </div>
        }
      >
        <LazyNetworkPage />
      </Suspense>
    );
  }

  const vendors = ROUTE_VENDORS[activeRoute];

  return (
    <div className="mx-auto flex w-full max-w-[1200px] flex-col gap-4 p-4">
      <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-5 shadow-[var(--shadow-card)]">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <h2 className="text-[15px] leading-[22px] font-semibold text-primary">
                {t(ROUTE_TITLE_KEYS[activeRoute])}
              </h2>
              <Badge tone="info">{t('routes.phaseBadge')}</Badge>
            </div>
            <p className="max-w-[65ch] text-sm leading-[22px] text-muted">
              {t(`routes.descriptions.${activeRoute}`)}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {vendors.map((vendor) => (
              <VendorTile key={vendor} vendor={vendor} size={32} />
            ))}
          </div>
        </div>
      </section>

      {activeRoute === 'debug' ? (
        <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-4 shadow-[var(--shadow-card)]">
          <Tabs
            value={debugTab}
            onValueChange={setDebugTab}
            ariaLabel="Debug hub tabs"
            items={[
              { id: 'logs', label: 'Logs' },
              { id: 'dumps', label: 'Dumps & SQL N+1' },
              { id: 'mailpit', label: 'Mailpit :8025' },
            ]}
          />
          <div className="pt-4">
            <CodeWellDark title={`Debug · ${debugTab}`}>
              <bdi dir="ltr">
                {debugTab === 'logs'
                  ? 'Ring buffer ready · Tauri v2 Channel batching (32-50ms)'
                  : debugTab === 'dumps'
                    ? 'TCP :9912 + HTTP :9913 collector armed · N+1 threshold = 5'
                    : 'Sandboxed Mailpit host (:8025) isolated from window.__TAURI__'}
              </bdi>
            </CodeWellDark>
          </div>
        </section>
      ) : null}

      {activeRoute === 'settings' ? (
        <section className="rounded-[var(--radius-card)] border border-border-subtle bg-surface p-5 shadow-[var(--shadow-card)]">
          <div className="divide-y divide-border-subtle">
            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[13px] font-semibold text-primary">
                  Neutral Graphite dark mode
                </p>
                <p className="text-xs text-muted">
                  Architectural Light is the default daytime workspace theme.
                </p>
              </div>
              <Switch
                accent="brand"
                checked={theme === 'dark'}
                onCheckedChange={() => toggleTheme()}
                label="Toggle dark mode"
              />
            </div>

            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[13px] font-semibold text-primary">
                  Interface language (EN / ID)
                </p>
                <p className="text-xs text-muted">
                  Drop-in locales load from <MonoChip>locales/en.json</MonoChip> and{' '}
                  <MonoChip>locales/id.json</MonoChip>.
                </p>
              </div>
              <Switch
                accent="brand"
                checked={language === 'id'}
                onCheckedChange={() => toggleLanguage()}
                label="Switch Indonesian language"
              />
            </div>

            <div className="flex items-center justify-between gap-4 py-3">
              <div>
                <p className="text-[13px] font-semibold text-primary">
                  Reduce motion
                </p>
                <p className="text-xs text-muted">
                  Sets <MonoChip>data-reduce-motion="true"</MonoChip> across the shell.
                </p>
              </div>
              <Switch
                accent="brand"
                checked={reduceMotion}
                onCheckedChange={setReduceMotion}
                label="Toggle reduced motion"
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-4 py-3">
              <div className="min-w-0 flex-1">
                <p className="text-[13px] font-semibold text-primary">
                  {t('tray.settingsTitle')}
                </p>
                <p className="text-xs text-muted">{t('tray.settingsDesc')}</p>
              </div>
              <div
                role="radiogroup"
                aria-label={t('tray.settingsTitle')}
                className="flex flex-wrap items-center gap-2"
              >
                {(
                  [
                    { id: 'classic', label: t('tray.modeClassic') },
                    { id: 'modern_popover', label: t('tray.modeModern') },
                  ] as const
                ).map((opt) => {
                  const selected = trayStyle === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      role="radio"
                      aria-checked={selected}
                      disabled={trayBusy}
                      data-testid={`settings-tray-style-${opt.id}`}
                      onClick={() => {
                        void handleTrayStyleChange(opt.id);
                      }}
                      className={[
                        'rounded-[var(--radius-control)] border px-3 py-1.5 text-xs font-medium cursor-pointer',
                        'transition-colors duration-150 ease-[var(--ease-standard)]',
                        selected
                          ? 'border-brand-accent bg-brand-wash font-semibold text-primary'
                          : 'border-border-strong bg-elevated text-muted hover:bg-hover hover:text-primary',
                      ].join(' ')}
                    >
                      {opt.label}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </section>
      ) : null}
    </div>
  );
}
