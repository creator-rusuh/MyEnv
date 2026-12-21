import { useEffect, useMemo, useRef, useState } from 'react';
import { CornerDownLeft, Search, X } from 'lucide-react';
import { MonoChip } from '@/components/ui/MonoChip';
import { useI18n } from '@/lib/useI18n';
import { useAppStore, type AppRoute } from '@/stores/useAppStore';

interface PaletteCommand {
  id: string;
  section: 'navigation' | 'actions';
  label: string;
  shortcut?: string;
  run: () => void;
}

export function CommandPalette() {
  const { t } = useI18n();
  const activeDrawer = useAppStore((s) => s.activeDrawer);
  const closeDrawer = useAppStore((s) => s.closeDrawer);
  const setActiveRoute = useAppStore((s) => s.setActiveRoute);
  const toggleTheme = useAppStore((s) => s.toggleTheme);
  const toggleSidebar = useAppStore((s) => s.toggleSidebar);
  const setActiveDrawer = useAppStore((s) => s.setActiveDrawer);

  const [query, setQuery] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const scrimRef = useRef<HTMLDivElement | null>(null);
  const pointerDownOnScrimRef = useRef(false);

  const isOpen = activeDrawer === 'commandPalette';

  useEffect(() => {
    if (!isOpen) {
      setQuery('');
      return;
    }

    const previousFocus =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    inputRef.current?.focus();

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        closeDrawer();
        return;
      }

      if (event.key === 'Tab' && dialogRef.current) {
        const focusables = Array.from(
          dialogRef.current.querySelectorAll<HTMLElement>(
            'input:not([disabled]), button:not([disabled])',
          ),
        );
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (!first || !last) {
          event.preventDefault();
          return;
        }

        const focusIsOutside = !dialogRef.current.contains(document.activeElement);
        if (event.shiftKey && (document.activeElement === first || focusIsOutside)) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && (document.activeElement === last || focusIsOutside)) {
          event.preventDefault();
          first.focus();
        }
      }
    };

    document.addEventListener('keydown', handleKeyDown, true);
    return () => {
      document.removeEventListener('keydown', handleKeyDown, true);
      // A command can open another drawer; don't steal focus from its contents.
      if (useAppStore.getState().activeDrawer === 'none' && previousFocus?.isConnected) {
        previousFocus.focus();
      }
    };
  }, [isOpen, closeDrawer]);

  const commands = useMemo<PaletteCommand[]>(() => {
    const routes: Array<{ id: AppRoute; key: string }> = [
      { id: 'dashboard', key: 'nav.dashboard' },
      { id: 'startup-groups', key: 'nav.startupGroups' },
      { id: 'sites', key: 'nav.sites' },
      { id: 'services', key: 'nav.services' },
      { id: 'databases', key: 'nav.databases' },
      { id: 'network', key: 'nav.network' },
      { id: 'environment', key: 'nav.environment' },
      { id: 'debug', key: 'nav.debug' },
      { id: 'cron', key: 'nav.cron' },
      { id: 'ai-mcp', key: 'nav.aiMcp' },
      { id: 'settings', key: 'nav.settings' },
    ];

    const navCommands: PaletteCommand[] = routes.map((route) => ({
      id: `route-${route.id}`,
      section: 'navigation',
      label: t(route.key),
      run: () => {
        setActiveRoute(route.id);
        closeDrawer();
      },
    }));

    const actionCommands: PaletteCommand[] = [
      {
        id: 'action-theme',
        section: 'actions',
        label: t('palette.actionToggleTheme'),
        run: () => {
          toggleTheme();
          closeDrawer();
        },
      },
      {
        id: 'action-sidebar',
        section: 'actions',
        label: t('palette.actionToggleSidebar'),
        shortcut: 'Ctrl+B',
        run: () => {
          toggleSidebar();
          closeDrawer();
        },
      },
      {
        id: 'action-terminal',
        section: 'actions',
        label: t('palette.actionOpenTerminal'),
        shortcut: 'Ctrl+J',
        run: () => setActiveDrawer('terminal'),
      },
      {
        id: 'action-toolbox',
        section: 'actions',
        label: t('palette.actionOpenToolbox'),
        shortcut: 'Ctrl+Shift+T',
        run: () => setActiveDrawer('toolbox'),
      },
    ];

    return [...navCommands, ...actionCommands];
  }, [t, setActiveRoute, closeDrawer, toggleTheme, toggleSidebar, setActiveDrawer]);

  if (!isOpen) {
    return null;
  }

  const normalized = query.trim().toLowerCase();
  const filtered = normalized
    ? commands.filter((cmd) => cmd.label.toLowerCase().includes(normalized))
    : commands;

  return (
    <div
      ref={scrimRef}
      data-testid="command-palette-scrim"
      className="myenv-overlay-scrim myenv-scrim flex items-start justify-center px-4 pt-12"
      onPointerDown={(event) => {
        pointerDownOnScrimRef.current = event.target === scrimRef.current;
      }}
      onPointerUp={(event) => {
        if (pointerDownOnScrimRef.current && event.target === scrimRef.current) {
          closeDrawer();
        }
        pointerDownOnScrimRef.current = false;
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-label={t('palette.title')}
        data-testid="command-palette"
        className="flex w-full max-w-[560px] flex-col overflow-hidden rounded-[var(--radius-card)] border border-border-subtle bg-elevated text-primary shadow-[var(--shadow-overlay)] overscroll-contain"
      >
        <div className="flex items-center gap-2 border-b border-border-subtle px-3 py-2.5">
          <Search className="h-4 w-4 shrink-0 text-muted" strokeWidth={1.5} aria-hidden="true" />
          <input
            ref={inputRef}
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            aria-label={t('palette.searchLabel')}
            placeholder={t('palette.placeholder')}
            className="h-7 flex-1 bg-transparent text-[13px] leading-5 text-primary placeholder:text-muted focus:outline-none"
          />
          <button
            type="button"
            onClick={closeDrawer}
            aria-label={t('modal.close')}
            className="inline-flex h-6 w-6 items-center justify-center rounded-[var(--radius-chip)] text-muted hover:bg-hover hover:text-primary cursor-pointer"
          >
            <X className="h-3.5 w-3.5" strokeWidth={1.5} aria-hidden="true" />
          </button>
        </div>

        {/* Strictly sequential native Tab focus navigation (WCAG SC 2.4.3) */}
        <div className="max-h-[340px] overflow-y-auto p-2">
          {filtered.length === 0 ? (
            <p className="px-3 py-6 text-center text-xs text-muted">{t('palette.noResults')}</p>
          ) : (
            <div className="flex flex-col gap-0.5">
              {filtered.map((cmd) => (
                <button
                  key={cmd.id}
                  type="button"
                  onClick={cmd.run}
                  className="flex w-full items-center justify-between gap-2 rounded-[var(--radius-control)] px-3 py-2 text-start text-[13px] leading-5 text-primary hover:bg-hover cursor-pointer"
                >
                  <span className="truncate">{cmd.label}</span>
                  <span className="flex shrink-0 items-center gap-2">
                    {cmd.shortcut ? <MonoChip asKbd>{cmd.shortcut}</MonoChip> : null}
                    <CornerDownLeft
                      className="h-3.5 w-3.5 text-muted"
                      strokeWidth={1.5}
                      aria-hidden="true"
                    />
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-border-subtle bg-sidebar px-3 py-2 text-xs text-muted">
          <span>{t('palette.hintTab')}</span>
          <MonoChip asKbd>Ctrl+K</MonoChip>
        </div>
      </div>
    </div>
  );
}
