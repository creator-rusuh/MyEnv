import type { ComponentType } from 'react';
import {
  Bug,
  Clock,
  Cpu,
  Database,
  Globe,
  Layers,
  LayoutDashboard,
  Network,
  Settings,
  SlidersHorizontal,
  Sparkles,
} from 'lucide-react';
import { StackHealthPill } from '@/components/chrome/StackHealthPill';
import { useI18n } from '@/lib/useI18n';
import {
  useAppStore,
  type MainDestinationRoute,
} from '@/stores/useAppStore';

export type SidebarDisplayState = 'expanded' | 'icon-rail';

export interface SidebarProps {
  state?: SidebarDisplayState;
  className?: string;
}

interface NavItemDef {
  id: MainDestinationRoute;
  labelKey: string;
  icon: ComponentType<{ className?: string; strokeWidth?: number }>;
  showSiteCount?: boolean;
}

interface NavGroupDef {
  id: string;
  eyebrowKey: string;
  items: NavItemDef[];
}

export const SIDEBAR_GROUPS: NavGroupDef[] = [
  {
    id: 'primary',
    eyebrowKey: 'nav.groupPrimary',
    items: [
      { id: 'dashboard', labelKey: 'nav.dashboard', icon: LayoutDashboard },
      { id: 'startup-groups', labelKey: 'nav.startupGroups', icon: Layers },
      { id: 'sites', labelKey: 'nav.sites', icon: Globe, showSiteCount: true },
    ],
  },
  {
    id: 'stack',
    eyebrowKey: 'nav.groupStack',
    items: [
      { id: 'services', labelKey: 'nav.services', icon: Cpu },
      { id: 'databases', labelKey: 'nav.databases', icon: Database },
      { id: 'network', labelKey: 'nav.network', icon: Network },
      { id: 'environment', labelKey: 'nav.environment', icon: SlidersHorizontal },
    ],
  },
  {
    id: 'debug',
    eyebrowKey: 'nav.groupDebug',
    items: [
      { id: 'debug', labelKey: 'nav.debug', icon: Bug },
      { id: 'cron', labelKey: 'nav.cron', icon: Clock },
      { id: 'ai-mcp', labelKey: 'nav.aiMcp', icon: Sparkles },
    ],
  },
];

export function Sidebar({ state, className = '' }: SidebarProps) {
  const { t } = useI18n();
  const sidebarCollapsed = useAppStore((s) => s.sidebarCollapsed);
  const activeRoute = useAppStore((s) => s.activeRoute);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const siteCount = useAppStore((s) => s.siteCount);

  const isRail = state ? state === 'icon-rail' : sidebarCollapsed;
  const settingsActive = activeRoute === 'settings';

  return (
    <aside
      aria-label="Primary navigation"
      data-testid="app-sidebar"
      data-state={isRail ? 'icon-rail' : 'expanded'}
      className={[
        'flex shrink-0 flex-col border-e border-border-subtle bg-sidebar select-none',
        'transition-[width] duration-200 ease-[var(--ease-standard)]',
        isRail
          ? 'w-[var(--sidebar-width-rail)]'
          : 'w-[var(--sidebar-width-expanded)]',
        className,
      ]
        .filter(Boolean)
        .join(' ')}
    >
      {/* Scrollable center region: 10 v1.0 destinations safe <= 580px at 150% DPI */}
      <nav
        aria-label="Workspace modules"
        className="myenv-sidebar-scroll flex flex-col gap-3 px-2 py-3"
      >
        {SIDEBAR_GROUPS.map((group, groupIndex) => (
          <div key={group.id} className="flex flex-col gap-0.5">
            {isRail ? (
              groupIndex > 0 ? (
                <div
                  role="separator"
                  className="mx-2 my-1.5 border-t border-border-strong"
                />
              ) : null
            ) : (
              <div className="px-2.5 pb-1 text-[11px] leading-4 font-semibold tracking-[0.03em] text-muted">
                {t(group.eyebrowKey)}
              </div>
            )}

            {group.items.map((item) => {
              const Icon = item.icon;
              const label = t(item.labelKey);
              const isActive = activeRoute === item.id;

              return (
                <button
                  key={item.id}
                  type="button"
                  data-nav-item={item.id}
                  aria-current={isActive ? 'page' : undefined}
                  aria-label={label}
                  title={isRail ? label : undefined}
                  onClick={() => setActiveRoute(item.id)}
                  className={[
                    'relative flex items-center rounded-[var(--radius-control)] border text-[13px] leading-5',
                    'transition-colors duration-150 ease-[var(--ease-standard)] cursor-pointer',
                    isRail
                      ? 'mx-auto h-9 w-9 justify-center p-0'
                      : 'h-8 w-full justify-between px-2.5',
                    isActive
                      ? 'border-border-subtle bg-elevated font-semibold text-primary shadow-[var(--shadow-card)]'
                      : 'border-transparent bg-transparent font-medium text-muted hover:bg-hover hover:text-primary',
                  ].join(' ')}
                >
                  {isActive ? (
                    <span
                      aria-hidden="true"
                      className="absolute start-0 top-1.5 bottom-1.5 w-0.5 rounded-full bg-brand-accent"
                    />
                  ) : null}

                  <span
                    className={[
                      'flex min-w-0 items-center',
                      isRail ? 'justify-center' : 'gap-2.5',
                    ].join(' ')}
                  >
                    <Icon
                      className={[
                        'h-[18px] w-[18px] shrink-0',
                        isActive ? 'text-brand-accent' : 'text-current',
                      ].join(' ')}
                      strokeWidth={1.5}
                    />
                    {!isRail ? <span className="truncate">{label}</span> : null}
                  </span>

                  {!isRail && item.showSiteCount ? (
                    <span className="font-mono-ops inline-flex items-center gap-1 rounded-[var(--radius-pill)] border border-border-subtle bg-subtle px-1.5 py-0 text-xs leading-4 font-medium text-muted">
                      <span
                        aria-hidden="true"
                        className="h-1.5 w-1.5 rounded-full bg-running-dot"
                      />
                      <bdi dir="ltr">{siteCount}</bdi>
                    </span>
                  ) : null}
                </button>
              );
            })}
          </div>
        ))}
      </nav>

      {/* Pinned footer: NEVER clipped at 150% DPI */}
      <div className="shrink-0 space-y-1.5 border-t border-border-subtle p-2">
        <StackHealthPill
          collapsed={isRail}
          onClick={() => setActiveRoute('settings')}
        />

        <button
          type="button"
          data-nav-item="settings"
          aria-current={settingsActive ? 'page' : undefined}
          aria-label={t('nav.settings')}
          title={isRail ? t('nav.settings') : undefined}
          onClick={() => setActiveRoute('settings')}
          className={[
            'relative flex items-center rounded-[var(--radius-control)] border text-[13px] leading-5',
            'transition-colors duration-150 ease-[var(--ease-standard)] cursor-pointer',
            isRail
              ? 'mx-auto h-9 w-9 justify-center p-0'
              : 'h-8 w-full gap-2.5 px-2.5',
            settingsActive
              ? 'border-border-subtle bg-elevated font-semibold text-primary shadow-[var(--shadow-card)]'
              : 'border-transparent bg-transparent font-medium text-muted hover:bg-hover hover:text-primary',
          ].join(' ')}
        >
          {settingsActive ? (
            <span
              aria-hidden="true"
              className="absolute start-0 top-1.5 bottom-1.5 w-0.5 rounded-full bg-brand-accent"
            />
          ) : null}
          <Settings
            className={[
              'h-[18px] w-[18px] shrink-0',
              settingsActive ? 'text-brand-accent' : 'text-current',
            ].join(' ')}
            strokeWidth={1.5}
          />
          {!isRail ? <span className="truncate">{t('nav.settings')}</span> : null}
        </button>
      </div>
    </aside>
  );
}
